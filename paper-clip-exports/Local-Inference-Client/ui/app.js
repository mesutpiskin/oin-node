import {
  initial,
  snapshot,
  recovery,
  validPort,
  commandArgs,
} from "./state.mjs";
import { captureControls, restoreControls } from "./interaction.mjs";
const $ = (id) => document.getElementById(id);
const bridge = window.__TAURI__;
let state = initial(),
  page = "models",
  sharing = null,
  current = null,
  draft = "",
  history = [],
  runs = [],
  pending = false;
const defaults = {
  backend: "Metal",
  threads: 4,
  context: 2048,
  gpuLayers: "",
  temperature: 0.7,
  topP: 0.9,
  topK: 40,
  seed: 42,
  repeatPenalty: 1,
  maxTokens: 256,
};
function controls(values) {
  for (const [id, value] of Object.entries(values))
    if (id in defaults) $(id).value = value ?? "";
  updateMode();
}
function updateMode() {
  $("gpuLayers").disabled = $("backend").value === "CPU";
  const greedy = Number($("temperature").value) === 0;
  for (const id of ["topK", "topP", "seed"]) $(id).disabled = greedy;
  $("greedy").textContent = greedy
    ? "Greedy decoding ignores Top-P, Top-K and seed."
    : "Higher values increase randomness.";
}
controls(defaults);
$("backend").onchange = $("temperature").oninput = updateMode;
$("reset").onclick = () => {
  controls(defaults);
  $("stops").value = "";
  $("system").value = "";
};
function loading() {
  const backend = $("backend").value;
  return {
    backend,
    context: +$("context").value,
    threads: +$("threads").value,
    gpuLayers:
      backend === "CPU" || !$("gpuLayers").value ? null : +$("gpuLayers").value,
  };
}
function sampling() {
  const values = { stop: $("stops").value.split("\n").filter(Boolean) };
  for (const id of [
    "maxTokens",
    "temperature",
    "topK",
    "topP",
    "seed",
    "repeatPenalty",
  ])
    values[id] = +$(id).value;
  return values;
}
function node(tag, text, cls) {
  const n = document.createElement(tag);
  if (text != null) n.textContent = text;
  if (cls) n.className = cls;
  return n;
}
function button(label, fn, disabled = false, cls) {
  const b = node("button", label, cls);
  b.disabled = disabled;
  b.type = "button";
  b.onclick = fn;
  return b;
}
function call(name, args = {}) {
  return bridge.core.invoke(name, commandArgs(state, args));
}
function fail(e) {
  $("error").hidden = false;
  $("error").textContent = (e?.code || "ERROR") + " · " + recovery(e?.code);
}
async function refresh() {
  state = snapshot(state, await bridge.core.invoke("client_snapshot"));
  render();
}
async function action(fn, interrupt = false) {
  if (pending && !interrupt) return;
  if (!interrupt) pending = true;
  $("error").hidden = true;
  render();
  try {
    await fn();
  } catch (e) {
    fail(e);
  } finally {
    if (!interrupt) pending = false;
    try {
      await refresh();
    } catch (e) {
      fail(e);
    }
  }
}
const modelName = (id) =>
  state.catalog.find((m) => m.sha256 === id)?.name ||
  "Local GGUF · " + id.slice(0, 10);
function navigate(next) {
  page = next;
  $("view").replaceChildren();
  $("error").hidden = true;
  render();
}
for (const b of document.querySelectorAll("[data-page]"))
  b.onclick = () => navigate(b.dataset.page);
function load(modelId) {
  if (!$("load").reportValidity()) return;
  const settings = loading();
  action(async () => {
    await call("model_load", { modelId, context: settings.context, settings });
    activeLoad = settings;
    await save(modelId, settings, sampling());
    if (historyModel !== modelId) {
      history = [];
      draft = "";
      historyModel = modelId;
    }
    navigate("chat");
  });
}
let historyModel = null,
  activeLoad = null;
async function save(modelId, settings, values) {
  try {
    await call("model_preferences", {
      modelId,
      settings,
      sampling: { ...values, stop: [] },
    });
  } catch (e) {
    fail(e);
  }
}
async function restore(modelId) {
  const data = await call("model_preferences", { modelId });
  controls({ ...defaults, ...data?.settings, ...data?.sampling });
}
$("load").onsubmit = (e) => {
  e.preventDefault();
  if (state.model) load(state.model.id);
};
function models(view) {
  view.append(
    node("h2", "Models"),
    node("p", "Choose a model, review the settings, then load it into memory."),
  );
  const catalog = state.catalog[0];
  if (!catalog) return;
  const card = node("article");
  card.append(
    node("h3", "Verified download"),
    node("b", catalog.name),
    node("p", "Hugging Face · Qwen · Q4_K_M · 1.12 GB · Apache-2.0"),
    node("small", "Revision " + catalog.revision),
    node("small", "SHA-256 " + catalog.sha256),
  );
  if (state.download)
    card.append(
      node("p", state.download.percent + "% · " + state.download.status),
      button(
        "Cancel download",
        () => action(() => call("download_cancel"), true),
        state.download.status === "cancelling",
      ),
    );
  else if (!state.models.some((m) => m.id === catalog.sha256))
    card.append(
      button(
        "Download",
        () => action(() => call("model_download", { catalogId: catalog.id })),
        pending,
        "primary",
      ),
    );
  else card.append(node("small", "Saved on this Mac"));
  view.append(card, node("h3", "On this Mac"));
  for (const m of state.models) {
    const row = node("article");
    const selected = m.id === state.model?.id;
    row.append(
      node("b", modelName(m.id)),
      node("small", m.id),
      button("Restore settings", () => action(() => restore(m.id)), pending),
      button(
        "Estimate memory",
        () =>
          action(() =>
            call("model_estimate", {
              modelId: m.id,
              context: loading().context,
            }),
          ),
        pending,
      ),
      button(
        selected ? "Reload" : "Load",
        () => load(m.id),
        pending || !!sharing || state.busy,
        "primary",
      ),
    );
    if (selected)
      row.append(
        button(
          "Unload",
          () => action(() => call("model_unload")),
          pending || !!sharing || state.busy,
        ),
      );
    else
      row.append(
        button(
          "Remove copy",
          () => {
            if (window.confirm("Remove this managed copy?"))
              action(() => call("model_remove", { modelId: m.id }));
          },
          pending || state.busy,
        ),
      );
    view.append(row);
  }
  if (state.hardware.estimatedMemory)
    view.append(
      node(
        "small",
        "Last estimate · " +
          (state.hardware.estimatedMemory / 2 ** 30).toFixed(2) +
          " GiB",
      ),
    );
  view.append(
    button(
      "＋ Import local GGUF",
      () =>
        action(async () => {
          const picked = await call("model_pick");
          if (!picked) return;
          const dialog = $("confirm");
          dialog.returnValue = "cancel";
          dialog.showModal();
          await new Promise((resolve) => (dialog.onclose = resolve));
          if (dialog.returnValue === "accept")
            await call("model_import", {
              selectionId: picked.selectionId,
              acceptUnverified: true,
            });
        }),
      pending,
    ),
  );
}
function metricText(m) {
  return [
    m.tokensPerSecond != null ? m.tokensPerSecond.toFixed(1) + " tok/s" : null,
    m.firstTokenMs != null ? "First content " + m.firstTokenMs + " ms" : null,
    m.completionTokens != null ? m.completionTokens + " output tokens" : null,
    m.finishReason,
  ]
    .filter(Boolean)
    .join(" · ");
}
function send(retry = false) {
  if (current || pending || state.busy || state.model?.status !== "ready")
    return;
  if (!$("sampling").checkValidity()) {
    $("sampling").querySelector("details").open = true;
    $("sampling").reportValidity();
    return;
  }
  const content = retry ? history.at(-2)?.content : draft.trim();
  if (!content) return;
  const base = retry ? history.slice(0, -2) : history;
  const user = { role: "user", content };
  const messages = [...base, user].map(({ role, content }) => ({
    role,
    content,
  }));
  if ($("system").value)
    messages.unshift({ role: "system", content: $("system").value });
  const id = crypto.randomUUID(),
    options = sampling(),
    modelId = state.model.id;
  const turn = {
    id,
    base,
    user,
    text: "",
    seq: 0,
    options,
    modelId,
    hardware: { ...state.hardware },
  };
  current = turn;
  draft = "";
  $("composerText").value = "";
  action(async () => {
    try {
      await call("chat_start", {
        requestId: id,
        modelId,
        messages,
        context: turn.hardware.context,
        sampling: options,
      });
    } catch (e) {
      if (current === turn) {
        current = null;
        draft = content;
        if ($("composerText")) $("composerText").value = draft;
      }
      throw e;
    }
  });
}
function message(parent, role, content) {
  const box = node("article");
  const body = node("div", content, "message");
  box.append(node("h3", role === "user" ? "You" : "Assistant"), body);
  parent.append(box);
  return body;
}
function chat(view) {
  const top = node("div", null, "row");
  top.append(
    node("h2", "Local chat"),
    button(
      "＋ New chat",
      () => {
        history = [];
        draft = "";
        navigate("chat");
      },
      !!current,
    ),
  );
  view.append(top);
  if (state.model?.status !== "ready")
    view.append(button("Load a model to start", () => navigate("models")));
  for (const m of current?.base || history) {
    message(view, m.role, m.content);
    if (m.metrics) view.append(node("small", metricText(m.metrics)));
  }
  if (current) {
    message(view, "user", current.user.content);
    message(view, "assistant", current.text).id = "stream";
  } else if (history.length)
    view.append(button("↻ Retry", () => send(true), state.busy || pending));
  const box = node("div");
  box.id = "composer";
  const field = node("textarea");
  field.id = "composerText";
  field.placeholder = "Message your local model…";
  field.value = draft;
  field.oninput = () => (draft = field.value);
  field.onkeydown = (e) => {
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      send();
    }
  };
  const row = node("div", null, "row");
  row.append(
    node("small", "Shift + Enter for a new line"),
    button(
      "Send ↑",
      () => send(),
      pending || state.busy || !!current || state.model?.status !== "ready",
      "primary",
    ),
  );
  box.append(field, row);
  view.append(box);
}
function api(view) {
  view.append(
    node("h2", "API sharing"),
    node(
      "p",
      "Serve the loaded model to one request at a time. Remote conversations stay out of local chat.",
    ),
  );
  if (sharing) {
    view.append(
      node("h3", "Listening"),
      node("code", sharing.endpoint),
      node("p", "GET /v1/models · POST /v1/chat/completions"),
    );
    if (sharing.token) {
      const secret = node("input");
      secret.type = "password";
      secret.readOnly = true;
      secret.value = sharing.token;
      secret.setAttribute("aria-label", "Session token");
      view.append(
        secret,
        button("Reveal / hide", () => {
          secret.type = secret.type === "password" ? "text" : "password";
          secret.select();
        }),
      );
    } else view.append(node("p", "Reopen sharing to issue a new token."));
    if (sharing.certificate) {
      const cert = node("textarea");
      cert.readOnly = true;
      cert.value = sharing.certificate;
      cert.setAttribute("aria-label", "TLS certificate");
      view.append(
        node(
          "p",
          "Transfer this certificate to the web server over a trusted channel. Pin it before sending the token.",
        ),
        cert,
      );
    }
    view.append(
      node(
        "small",
        "Keep the Bearer token on the server. Stopping sharing revokes it.",
      ),
      button(
        "Stop sharing",
        () =>
          action(async () => {
            await call("api_close");
            sharing = null;
          }, true),
        false,
        "primary",
      ),
    );
    return;
  }
  const address = node("input");
  address.id = "address";
  address.value = "127.0.0.1";
  const port = node("input");
  port.id = "port";
  port.value = "8443";
  for (const [label, input] of [
    ["Local IPv4 address", address],
    ["Port", port],
  ]) {
    const l = node("label", label);
    l.append(input);
    view.append(l);
  }
  view.append(
    node(
      "p",
      "127.0.0.1 uses HTTP on this Mac only. Enter this Mac’s private LAN address to enable HTTPS. Anyone with the session token and network access can use your model.",
    ),
    button(
      "Start sharing",
      () => {
        if (!validPort(port.value)) return fail({ code: "BIND_FAILED" });
        action(async () => {
          sharing = await call("api_open", {
            address: address.value,
            port: +port.value,
          });
        });
      },
      pending || state.model?.status !== "ready" || state.busy,
      "primary",
    ),
  );
  if (state.model?.status !== "ready")
    view.append(node("small", "Load a model first."));
}
function compare(view) {
  view.append(
    node("h2", "Compare runs"),
    node(
      "p",
      "The latest two local responses appear here. Change one setting and retry the same prompt.",
    ),
  );
  for (const r of runs) {
    const card = node("article");
    card.append(
      node("b", modelName(r.modelId) + " · " + r.hardware.backend),
      node("p", metricText(r.metrics)),
      node(
        "small",
        r.hardware.context +
          " context · " +
          r.hardware.threads +
          " threads · " +
          (r.hardware.gpuLayers ?? "—") +
          " GPU layers",
      ),
      node(
        "small",
        "Peak memory " +
          (r.metrics.peakMemoryBytes
            ? (r.metrics.peakMemoryBytes / 2 ** 20).toFixed(0) + " MiB"
            : "unavailable"),
      ),
      node("code", JSON.stringify(r.options)),
      node("p", r.text),
    );
    view.append(card);
  }
}
function render() {
  const m = state.model,
    h = state.hardware;
  $("model").textContent = m
    ? modelName(m.id) + " · " + m.status
    : "No model loaded";
  $("status").textContent =
    (h.backend || "Idle") + "　·　" + (sharing ? "API on" : "API off");
  $("activity").textContent = state.busy
    ? current
      ? "Generating locally"
      : "API request active"
    : "";
  $("stop").hidden = !state.busy;
  $("apply").disabled = !m || state.busy || pending || !!sharing;
  $("active").textContent = sharing
    ? "Stop sharing before reloading."
    : m?.status === "ready"
      ? "Active · " +
        h.backend +
        " · " +
        h.context +
        " tokens · " +
        h.threads +
        " threads · " +
        (h.gpuLayers ?? "—") +
        " GPU layers · " +
        state.metrics.loadMs +
        " ms"
      : "Changes take effect when loading.";
  for (const b of document.querySelectorAll("[data-page]"))
    b.classList.toggle("current", b.dataset.page === page);
  const view = $("view");
  const saved = captureControls(view).filter((c) =>
    ["address", "port", "composerText"].includes(c.id),
  );
  view.replaceChildren();
  ({ models, chat, api, compare })[page](view);
  restoreControls(view, saved);
}
$("stop").onclick = () =>
  action(() => call("chat_cancel", { requestId: state.requestId }), true);
async function start() {
  const listen = (name, fn) => bridge.event.listen(name, (e) => fn(e.payload));
  await listen("client:state", (v) => {
    state = snapshot(state, v);
    render();
  });
  await listen("chat:token", (v) => {
    if (
      !current ||
      v.generation !== state.generation ||
      v.requestId !== current.id ||
      v.sequence !== current.seq + 1
    )
      return;
    current.seq++;
    current.text += v.text;
    if ($("stream")) $("stream").textContent = current.text;
  });
  await listen("chat:done", (v) => {
    if (
      !current ||
      v.generation !== state.generation ||
      v.requestId !== current.id
    )
      return;
    const t = current;
    current = null;
    if (v.error || v.finishReason === "cancelled") {
      draft = t.user.content;
      if ($("composerText")) $("composerText").value = draft;
      if (v.error && v.error !== "CANCELLED") fail({ code: v.error });
    } else {
      const metrics = { ...state.metrics, ...v };
      history = [
        ...t.base,
        t.user,
        { role: "assistant", content: t.text, metrics },
      ];
      if (activeLoad) void save(t.modelId, activeLoad, t.options);
      runs = [{ ...t, base: undefined, metrics }, ...runs].slice(0, 2);
    }
    render();
  });
  await refresh();
  if (state.models.length === 1) await restore(state.models[0].id);
  const info = await call("api_probe");
  if (info.enabled) sharing = info;
  render();
}
start().catch(fail);
