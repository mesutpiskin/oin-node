// Native validation remains authoritative. These checks explain a rejection before IPC.
export function stopError(lines) {
  if (lines.length > 4) return "Enter up to four stop sequences.";
  if (lines.some((line) => new TextEncoder().encode(line).length > 128))
    return "Each stop sequence can contain up to 128 UTF-8 bytes.";
  return "";
}

export function metricText(m) {
  return [
    m.tokensPerSecond != null ? m.tokensPerSecond.toFixed(1) + " tok/s" : null,
    m.firstTokenMs != null ? "First content " + m.firstTokenMs + " ms" : null,
    m.durationMs != null ? "Total " + m.durationMs + " ms" : null,
    m.promptTokens != null ? m.promptTokens + " input tokens" : null,
    m.completionTokens != null ? m.completionTokens + " output tokens" : null,
    m.finishReason,
  ]
    .filter(Boolean)
    .join(" · ");
}

export function peakMemory(bytes) {
  return (
    "Peak helper RSS since load · " +
    (bytes > 0 ? (bytes / 2 ** 20).toFixed(0) + " MiB" : "unavailable")
  );
}

export const help = {
  backend:
    "Metal offloads layers to the Apple GPU. Choose CPU if Metal is unavailable.",
  threads: "CPU worker count, 1–64. More threads can increase contention.",
  context:
    "128–8192 tokens including the conversation, template and output. Larger contexts use more memory.",
  gpuLayers:
    "Leave empty to offload all supported layers. Applies on the next Metal load.",
  maxTokens:
    "Maximum new tokens, 1–2048. Leave room for the prompt in the active context.",
  temperature:
    "0–2. Zero picks the most likely token. Higher values increase randomness.",
  minP: "Exclude candidates below this fraction of the most probable token. Zero disables Min-P.",
  jsonObject:
    "JSON constrains generation to one object. The response appears when complete. Clear stop sequences first.",
  topP: "Keep a set of likely tokens up to this cumulative probability, 0.01–1.",
  topK: "Limit candidates to the most likely K tokens, 0–200. Zero disables this filter.",
  seed: "Random seed, 0–4294967294. Compare runs with the same model and settings.",
  repeatPenalty: "0.1–2. Values above 1 discourage repetition. 1 is neutral.",
  stops:
    "One per line, up to four. Matching text ends generation and is omitted from the answer.",
  system:
    "Instructions for local requests only. These are not saved or sent to API clients.",
};
