# CPU helper protocol

Implementation target: llama.cpp commit `7b923e60af99239b876f33c192b736623ab573cf` (b13368). `helper.cpp` uses its C ABI from a separate C++ process. No model path, URL, credential or listener is passed to the helper. A trusted parent supplies an already opened read-only model as descriptor 3. Windows handle transfer still requires implementation.

All stdin/stdout frames have a 32-byte little-endian header: version u32 (1), opcode u32, generation u64, request u64, sequence u32, payload length u32. Payloads are at most 65536 bytes. Init (1) carries context u32 (128–2048); ready (2) has no payload. Generate (3) carries UTF-8 rendered prompt, nonzero request and zero sequence. Token (4) carries raw tokenizer bytes and contiguous sequence starting at 1. Parent must join split UTF-8 sequences without replacement. Done (5) carries stop/length; error (6) carries a fixed code. Context overflow is rejected, never truncated. Greedy CPU generation reserves 64 output tokens. It is an initial adapter, not the final configurable sampling API.

Parent must validate headers, bound queues and impose read/write deadlines. To cancel, invalidate native output under the session lock, kill and wait for helper, then require reload. Close stdin to unload normally. Helper process separation alone does not restrict filesystem/network permissions: platform sandbox policies and their tests remain required before product acceptance.

No prompt or result logging is implemented in this helper. Library logs are suppressed. Source does not install an HTTP endpoint. The official prebuilt completion CLI is used only for a separate smoke test, never as the product engine.
