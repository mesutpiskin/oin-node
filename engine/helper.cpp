// Pinned llama.cpp C ABI, isolated process; model is read-only inherited fd 3.
// stdin/stdout carry requests and replies. Private fd 4 carries cancellation.
#include "llama.h"
#include "ggml-backend.h"
#include <algorithm>
#include <memory>
#include <string>
#include <vector>
#include <sys/socket.h>
#include <sys/resource.h>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>

static constexpr uint32_t limit = 65536;
struct frame { uint32_t op, sequence, size; uint64_t generation, request; char data[limit]; };
static uint32_t read32(const unsigned char *p) { return uint32_t(p[0]) | uint32_t(p[1])<<8 | uint32_t(p[2])<<16 | uint32_t(p[3])<<24; }
static uint64_t read64(const unsigned char *p) { return uint64_t(read32(p)) | uint64_t(read32(p+4))<<32; }
static void write32(unsigned char *p,uint32_t n) { for(int i=0;i<4;i++)p[i]=(n>>(8*i))&255; }
static void write64(unsigned char *p,uint64_t n) { write32(p,n&0xffffffff);write32(p+4,n>>32); }
static bool receive(frame &f) {
    unsigned char h[32];
    if(fread(h,1,32,stdin)!=32 || read32(h)!=1)return false;
    f.op=read32(h+4); f.generation=read64(h+8); f.request=read64(h+16); f.sequence=read32(h+24); f.size=read32(h+28);
    return f.size<=limit && fread(f.data,1,f.size,stdin)==f.size;
}
static bool send_frame(const frame &f,uint32_t op,uint32_t sequence,const char *data,uint32_t size) {
    unsigned char h[32];write32(h,1);write32(h+4,op);write64(h+8,f.generation);write64(h+16,f.request);write32(h+24,sequence);write32(h+28,size);
    return fwrite(h,1,32,stdout)==32 && fwrite(data,1,size,stdout)==size && fflush(stdout)==0;
}
static bool send(const frame &f,uint32_t op,uint32_t sequence,const char *data,uint32_t size) {
#ifdef __APPLE__
    // Darwin reports ru_maxrss in bytes. This is the helper lifetime peak,
    // including resident mappings. Do not add Metal allocations on top.
    if (op == 2 || op == 5 || op == 6) {
        struct rusage usage{};
        if (getrusage(RUSAGE_SELF, &usage) == 0 && usage.ru_maxrss > 0) {
            unsigned char peak[8];
            write64(peak, usage.ru_maxrss);
            if (!send_frame(f, 7, sequence, reinterpret_cast<char *>(peak), sizeof(peak))) return false;
        }
    }
#endif
    return send_frame(f, op, sequence, data, size);
}
// Only consume the pinned runtime's layer allocation report. Never relay logs.
static unsigned offloaded = 0;
static void observe(ggml_log_level, const char *line, void *) {
    if (const char *p = strstr(line, "offloaded ")) {
        unsigned actual, total;
        if (sscanf(p, "offloaded %u/%u layers to GPU", &actual, &total) == 2 && actual <= total)
            offloaded = actual;
    }
}

static bool error(const frame &f, const char *code) {
    return send(f, 6, 0, code, strlen(code));
}

struct request_control {
    uint64_t request;
    bool interrupted = false;
    bool cancelled() {
        unsigned char buffer[8];
        while (recv(4, buffer, sizeof(buffer), MSG_DONTWAIT) == 8) {
            if (read64(buffer) == request) interrupted = true;
        }
        return interrupted;
    }
};

// Fixed grammar only: callers cannot provide recursive rules or arbitrary code.
// Restrict whitespace to avoid unbounded indentation and trailing blank lines.
static constexpr char object_grammar[] = R"GBNF(
root ::= object
value ::= object | array | string | number | "true" | "false" | "null"
object ::= "{" ws (string ws ":" ws value (ws "," ws string ws ":" ws value)* ws)? "}"
array ::= "[" ws (value (ws "," ws value)* ws)? "]"
string ::= "\"" ([^"\\\x00-\x1F] | "\\" (["\\/bfnrt] | "u" [0-9a-fA-F]{4}))* "\""
number ::= "-"? ("0" | [1-9] [0-9]*) ("." [0-9]+)? ([eE] [+-]? [0-9]+)?
ws ::= [ \t\n\r]{0,12}
)GBNF";

struct sampling {
    uint32_t maximum, top_k, seed;
    float temperature, top_p, repeat;
    float min_p = 0;
    bool json_object = false;
    uint8_t stop_code = 1;
    std::vector<std::string> markers;

    bool parse(const frame &f, uint32_t &offset) {
        if (f.size < 28) return false;
        const auto *p = reinterpret_cast<const unsigned char *>(f.data);
        maximum = read32(p);
        memcpy(&temperature, p + 4, 4);
        memcpy(&top_p, p + 8, 4);
        top_k = read32(p + 12);
        seed = read32(p + 16);
        memcpy(&repeat, p + 20, 4);
        uint32_t count = read32(p + 24);
        if (!(maximum >= 1 && maximum <= 2048 && temperature >= 0 && temperature <= 2 &&
              top_p > 0 && top_p <= 1 && top_k <= 200 && seed != UINT32_MAX &&
              repeat >= 0.1f && repeat <= 2 && count <= 4)) return false;
        offset = 28;
        if (f.op == 9) {
            if (f.size < 36) return false;
            memcpy(&min_p, p + 28, 4);
            uint32_t format = read32(p + 32);
            if (!(min_p >= 0 && min_p <= 1) || format > 1 || (format && count)) return false;
            json_object = format == 1;
            offset = 36;
        }
        while (count--) {
            if (offset + 4 > f.size) return false;
            uint32_t n = read32(p + offset);
            offset += 4;
            if (!n || n > 128 || offset + n > f.size) return false;
            markers.emplace_back(f.data + offset, n);
            offset += n;
        }
        return offset < f.size;
    }

    llama_sampler *chain(const llama_vocab *vocab) const {
        auto *s = llama_sampler_chain_init(llama_sampler_chain_default_params());
        if (json_object) {
            auto *grammar = llama_sampler_init_grammar(vocab, object_grammar, "root");
            if (!grammar) {
                llama_sampler_free(s);
                return nullptr;
            }
            llama_sampler_chain_add(s, grammar);
        }
        if (repeat != 1.0f)
            llama_sampler_chain_add(s, llama_sampler_init_penalties(llama_vocab_n_tokens(vocab), 64, repeat, 0, 0));
        if (temperature == 0) {
            llama_sampler_chain_add(s, llama_sampler_init_greedy());
        } else {
            if (top_k) llama_sampler_chain_add(s, llama_sampler_init_top_k(top_k));
            llama_sampler_chain_add(s, llama_sampler_init_top_p(top_p, 1));
            if (min_p > 0) llama_sampler_chain_add(s, llama_sampler_init_min_p(min_p, 1));
            llama_sampler_chain_add(s, llama_sampler_init_temp(temperature));
            llama_sampler_chain_add(s, llama_sampler_init_dist(seed));
        }
        return s;
    }

    // Withhold only the suffix that could still become a stop marker.
    size_t publishable(const std::string &bytes, bool &stop) {
        size_t first = std::string::npos;
        for (size_t i = 0; i < markers.size(); ++i) {
            size_t pos = bytes.find(markers[i]);
            if (pos < first) {
                first = pos;
                stop_code = uint8_t(3 + i);
            }
        }
        if (first != std::string::npos) {
            stop = true;
            return first;
        }
        size_t hold = 0;
        for (const auto &marker : markers) {
            for (size_t n = std::min(bytes.size(), marker.size() - 1); n > hold; --n) {
                if (bytes.compare(bytes.size() - n, n, marker, 0, n) == 0) {
                    hold = n;
                    break;
                }
            }
        }
        return bytes.size() - hold;
    }
};

static bool generate(const frame &f, llama_context *ctx, const llama_vocab *vocab, uint32_t context) {
    sampling settings;
    uint32_t offset;
    if (!settings.parse(f, offset)) return error(f, "INVALID_SETTINGS");
    const char *prompt = f.data + offset;
    const int size = f.size - offset;
    const int count = -llama_tokenize(vocab, prompt, size, nullptr, 0, true, true);
    if (count <= 0 || uint32_t(count) + settings.maximum > context) return error(f, "CONTEXT_LIMIT");
    std::vector<llama_token> tokens(count);
    if (llama_tokenize(vocab, prompt, size, tokens.data(), count, true, true) != count) return false;

    request_control control{f.request};
    llama_memory_clear(llama_get_memory(ctx), true);
    for (int i = 0; i < count && !control.cancelled(); i += 256) {
        if (llama_decode(ctx, llama_batch_get_one(tokens.data() + i, std::min(count - i, 256))))
            return error(f, "ENGINE_CRASH");
    }
    std::unique_ptr<llama_sampler, decltype(&llama_sampler_free)> sampler(settings.chain(vocab), llama_sampler_free);
    if (!sampler) return error(f, "INVALID_SETTINGS");
    unsigned char usage[4];
    write32(usage, count);
    if (!send(f, 8, 0, reinterpret_cast<const char *>(usage), sizeof(usage))) return false;
    uint32_t sequence = 0;
    bool stop = false;
    std::string pending;
    while (sequence < settings.maximum && !control.cancelled()) {
        auto token = llama_sampler_sample(sampler.get(), ctx, -1);
        if (llama_vocab_is_eog(vocab, token)) {
            stop = true;
            break;
        }
        char piece[4096];
        const int n = llama_token_to_piece(vocab, token, piece, sizeof(piece), 0, false);
        if (n < 0 || n > int(sizeof(piece))) return false;
        pending.append(piece, n);
        const size_t bytes = settings.publishable(pending, stop);
        if (!send(f, 4, ++sequence, pending.data(), bytes)) return false;
        pending.erase(0, bytes);
        if (stop) {
            pending.clear();
            break;
        }
        if (sequence < settings.maximum && !control.cancelled() &&
            llama_decode(ctx, llama_batch_get_one(&token, 1))) return error(f, "ENGINE_CRASH");
    }
    // A partial stop prefix at natural completion is ordinary text.
    unsigned char done[5];
    write32(done, count);
    done[4] = control.cancelled() ? 2 : (stop ? settings.stop_code : 0);
    std::string payload(reinterpret_cast<char *>(done), sizeof(done));
    if (!control.interrupted) payload += pending;
    return send(f, 5, sequence, payload.data(), payload.size());
}

int main() {
    llama_log_set(observe, nullptr);
    frame f{};
    if (!receive(f) || f.op != 1 || f.sequence || f.request || f.size != 12) return 2;
    const auto *init = reinterpret_cast<const unsigned char *>(f.data);
    const uint32_t context = read32(init), threads = read32(init + 4), layers = read32(init + 8);
    if (context < 128 || context > 8192 || threads < 1 || threads > 64 ||
        (layers > 256 && layers != UINT32_MAX)) return 2;
    const uint64_t generation = f.generation;
    FILE *file = fdopen(3, "rb");
    if (!file) return 2;
    llama_backend_init();
    ggml_backend_dev_t devices[] = {nullptr, nullptr};
    if (layers) {
        devices[0] = ggml_backend_dev_by_name("MTL0");
        if (!devices[0]) {
            error(f, "METAL_UNAVAILABLE");
            return 3;
        }
    }
    auto mp = llama_model_default_params();
    mp.devices = devices;
    mp.n_gpu_layers = layers == UINT32_MAX ? 999 : int(layers);
    auto *model = llama_model_load_from_file_ptr(file, mp);
    fclose(file);
    if (!model) {
        error(f, "INVALID_FORMAT");
        return 3;
    }
    const uint32_t maximum = llama_model_n_layer(model) + 1;
    char architecture[64] = {};
    const auto *vocab = llama_model_get_vocab(model);
    llama_model_meta_val_str(model, "general.architecture", architecture, sizeof(architecture));
    llama_token beginning = LLAMA_TOKEN_NULL;
    llama_token ending = LLAMA_TOKEN_NULL;
    const auto marker = [vocab](const char *text, llama_token &token) {
        return llama_tokenize(vocab, text, strlen(text), &token, 1, false, true) == 1 &&
               llama_vocab_is_control(vocab, token);
    };
    if ((strcmp(architecture, "qwen2") && strcmp(architecture, "llama")) ||
        !marker("<|im_start|>", beginning) ||
        !marker("<|im_end|>", ending) || beginning == ending || !llama_vocab_is_eog(vocab, ending)) {
        error(f, "UNSUPPORTED_MODEL");
        return 3;
    }
    if ((layers != UINT32_MAX && layers > maximum) || int(context) > llama_model_n_ctx_train(model)) {
        error(f, "INVALID_SETTINGS");
        return 3;
    }
    if (layers && offloaded != std::min(layers, maximum)) {
        error(f, "METAL_UNAVAILABLE");
        return 3;
    }

    auto cp = llama_context_default_params();
    cp.n_ctx = context;
    cp.n_batch = 256;
    cp.n_threads = cp.n_threads_batch = threads;
    cp.offload_kqv = cp.op_offload = layers != 0;
    auto *ctx = llama_init_from_model(model, cp);
    if (!ctx) {
        error(f, "OUT_OF_MEMORY");
        return 3;
    }
    char ready[256];
    int n = snprintf(ready, sizeof(ready),
        R"({"backend":"%s","context":%u,"threads":%d,"gpuLayers":%u,"maxGpuLayers":%u,"device":"%s"})",
        layers ? "Metal" : "CPU", context, llama_n_threads(ctx), offloaded, maximum,
        layers ? ggml_backend_dev_name(devices[0]) : "CPU");
    bool okay = n > 0 && size_t(n) < sizeof(ready) && send(f, 2, 0, ready, n);
    while (okay && receive(f)) {
        if ((f.op != 3 && f.op != 9) || f.generation != generation || f.sequence || f.request == 0) break;
        okay = generate(f, ctx, vocab, context);
    }
    llama_free(ctx);
    llama_model_free(model);
    llama_backend_free();
    return okay ? 0 : 4;
}
