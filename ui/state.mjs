export const initial = () => ({
  connected: false,
  generation: null,
  revision: -1,
  model: null,
  models: [],
  catalog: [],
  hardware: {},
  api: { enabled: false },
  download: null,
  metrics: {},
  busy: false,
  requestId: null,
  suppressOutput: false,
  messages: [],
});
export function snapshot(state, value) {
  if (
    !value ||
    !Number.isInteger(value.generation) ||
    !Number.isInteger(value.revision)
  )
    throw new Error("Invalid session state");
  if (state.generation !== null && value.generation < state.generation)
    return state;
  if (state.generation === value.generation && value.revision <= state.revision)
    return state;
  const same = state.generation === value.generation;
  const requestId = value.busy ? (value.requestId ?? null) : null;
  return {
    ...state,
    ...value,
    connected: true,
    messages: same ? state.messages : [],
    requestId,
    suppressOutput:
      same && requestId === state.requestId ? state.suppressOutput : false,
  };
}
export function token(state, e) {
  if (
    e.generation !== state.generation ||
    e.requestId !== state.requestId ||
    !state.busy ||
    e.sequence !== state.sequence + 1
  )
    return state;
  const messages = state.messages.map((m, i) =>
    i === state.messages.length - 1
      ? { ...m, text: state.suppressOutput ? m.text : m.text + e.text }
      : m,
  );
  return { ...state, messages, sequence: e.sequence };
}
export const recovery = (code) =>
  ({
    INVALID_PROFILE:
      "Use a unique profile name up to 32 characters. You can save 32 profiles.",
    INCOMPLETE_JSON:
      "Increase the output limit and retry. No complete JSON object was generated.",
    BUSY: "A generation is running. Stop it or wait for it to finish.",
    PREFERENCES_IO:
      "Check storage permissions and retry saving the model settings.",
    DISK_FULL:
      "Free space on the model volume and retry. Existing copies are preserved.",
    PERMISSION_DENIED:
      "Check file permissions and confirm the import of a trusted GGUF.",
    INVALID_MESSAGES: "Enter a nonempty message without reserved <| markers.",
    TIMEOUT: "The engine did not respond. Reload the model and retry.",
    INVALID_SETTINGS: "Check the settings and stop sequences.",
    CONTEXT_LIMIT:
      "Shorten the conversation, reduce output tokens or increase context.",
    OUT_OF_MEMORY: "Reduce the context size or use a smaller model.",
    HASH_MISMATCH: "The digest did not match. Download a clean copy.",
    INVALID_FORMAT: "Select a valid single-file GGUF model.",
    ENGINE_CRASH: "Reload the model and retry. Try CPU if Metal fails.",
    BIND_FAILED: "Check the local address and choose a free port.",
    PRIVATE_ADDRESS_REQUIRED:
      "Enter a private IPv4 address assigned to this Mac.",
    UNAVAILABLE:
      "Check model readiness and remove special <| markers from messages.",
    METAL_UNAVAILABLE: "Metal is unavailable. Choose CPU and reload.",
  })[code] || "Check the current model and settings, then try again.";
export function validPort(value) {
  return (
    /^\d+$/.test(String(value)) &&
    Number(value) >= 1024 &&
    Number(value) <= 65535
  );
}
export function canGenerate(s) {
  return s.connected && s.model?.status === "ready" && !s.busy;
}

export function commandArgs(state, args = {}) {
  if (!state.connected || !Number.isInteger(state.generation))
    throw { code: "UNAVAILABLE" };
  return { expectedGeneration: state.generation, ...args };
}
export function beginCancel(state) {
  return { ...state, suppressOutput: true };
}
export function done(state, e) {
  return e.generation === state.generation && e.requestId === state.requestId
    ? { ...state, busy: false, requestId: null, suppressOutput: false }
    : state;
}
