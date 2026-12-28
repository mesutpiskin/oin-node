// Pinned llama.cpp C ABI, isolated process; model is read-only inherited fd 3.
// stdin/stdout are the only application protocol channels. No HTTP server.
#include "llama.h"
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
static bool send(const frame &f,uint32_t op,uint32_t sequence,const char *data,uint32_t size) {
    unsigned char h[32];write32(h,1);write32(h+4,op);write64(h+8,f.generation);write64(h+16,f.request);write32(h+24,sequence);write32(h+28,size);
    return fwrite(h,1,32,stdout)==32 && fwrite(data,1,size,stdout)==size && fflush(stdout)==0;
}
static void quiet(enum ggml_log_level,const char *,void *) {}
int main() {
    llama_log_set(quiet,nullptr);
    frame f{};
    if(!receive(f)||f.op!=1||f.sequence!=0||f.size!=4)return 2;
    uint32_t context=read32(reinterpret_cast<unsigned char *>(f.data));
    if(context<128||context>2048)return 2;
    const uint64_t generation=f.generation;
    FILE *file=fdopen(3,"rb");if(!file)return 2;
    llama_backend_init();
    ggml_backend_dev_t cpu_only[]={nullptr};
    auto mp=llama_model_default_params();mp.n_gpu_layers=0;mp.devices=cpu_only;
    auto *model=llama_model_load_from_file_ptr(file,mp);fclose(file);
    if(!model){send(f,6,0,"INVALID_FORMAT",14);return 3;}
    auto cp=llama_context_default_params();cp.n_ctx=context;cp.n_batch=context;cp.n_threads=4;cp.n_threads_batch=4;cp.offload_kqv=false;cp.op_offload=false;
    auto *ctx=llama_init_from_model(model,cp);
    if(!ctx){send(f,6,0,"OUT_OF_MEMORY",13);llama_model_free(model);return 3;}
    const auto *vocab=llama_model_get_vocab(model);
    bool okay=send(f,2,0,"",0);
    while(okay && receive(f)) {
        if(f.op!=3||f.generation!=generation||f.sequence!=0||f.request==0)break;
        int count=-llama_tokenize(vocab,f.data,f.size,nullptr,0,true,true);
        // Reserve output capacity explicitly; never silently truncate context.
        if(count<=0||uint32_t(count)+64>context){okay=send(f,6,0,"CONTEXT_LIMIT",13);continue;}
        auto *tokens=static_cast<llama_token *>(malloc(sizeof(llama_token)*count));
        if(!tokens)break;
        if(llama_tokenize(vocab,f.data,f.size,tokens,count,true,true)!=count){free(tokens);break;}
        llama_memory_clear(llama_get_memory(ctx),true);
        auto batch=llama_batch_get_one(tokens,count);
        int result=llama_decode(ctx,batch);free(tokens);
        if(result){okay=send(f,6,0,"ENGINE_CRASH",12);continue;}
        auto *sampler=llama_sampler_init_greedy();uint32_t sequence=0;bool stop=false;
        for(int i=0;i<64 && okay;i++) {
            auto token=llama_sampler_sample(sampler,ctx,-1);
            if(llama_vocab_is_eog(vocab,token)){stop=true;break;}
            char piece[4096];int n=llama_token_to_piece(vocab,token,piece,sizeof(piece),0,false);
            if(n<0||n>int(sizeof(piece))){okay=false;break;}
            okay=send(f,4,++sequence,piece,n);
            batch=llama_batch_get_one(&token,1);
            if(llama_decode(ctx,batch)){okay=false;break;}
        }
        llama_sampler_free(sampler);
        if(okay)okay=send(f,5,sequence,stop?"stop":"length",stop?4:6);
    }
    llama_free(ctx);llama_model_free(model);llama_backend_free();
    return okay?0:4;
}
