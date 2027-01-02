import { filterPins, sizeText } from "./library.mjs";
import { monitor } from "./monitor.mjs";
import { help, stopError, metricText, peakMemory } from "./settings.mjs";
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
  minP: 0,
  jsonObject: false,
  topK: 40,
  seed: 42,
  repeatPenalty: 1,
  maxTokens: 256,
};
function controls(values) {
  for (const [id, value] of Object.entries(values)) {
    if (!Object.hasOwn(defaults, id)) continue;
    // Rust f32 values can arrive widened through IPC. Match the step of the numeric controls.
    $(id).value =
      typeof value === "number" &&
      ["temperature", "topP", "minP", "repeatPenalty"].includes(id)
        ? Number(value.toFixed(2))
        : (value ?? "");
  }
  updateMode();
}
function updateMode() {
  $("gpuLayers").disabled = $("backend").value === "CPU";
  const greedy = Number($("temperature").value) === 0;
  for (const id of ["topK", "topP", "minP", "seed"]) $(id).disabled = greedy;
  $("greedy").textContent = greedy
    ? "Greedy decoding ignores Top-P, Top-K, Min-P and seed."
    : "Higher values increase randomness.";
}
for (const [id, explanation] of Object.entries(help)) {
  $(id).title = explanation;
  $(id).setAttribute("aria-description", explanation);
}
function syncValidation() {
  $("stops").setCustomValidity(
    sampling().jsonObject && sampling().stop.length
      ? "Clear stop sequences for JSON output."
      : stopError(sampling().stop),
  );
  $("maxTokens").setCustomValidity(
    state.model?.status === "ready" &&
      +$("maxTokens").value >= state.hardware.context
      ? "Leave space for input tokens in the loaded context."
      : "",
  );
}
$("sampling").oninput = syncValidation;
$("sampling").onsubmit = (e) => e.preventDefault();
controls(defaults);
$("backend").onchange = $("temperature").oninput = updateMode;
$("reset").onclick = () => {
  selectProfile("Balanced");
  controls(defaults);
  describeLoad();
  $("stops").value = "";
  $("system").value = "";
  syncValidation();
};
const presets = new Map([
  ["Fast", { context: 1024, maxTokens: 128, temperature: 0 }],
  ["Balanced", {}],
  ["Quality", { context: 4096, maxTokens: 512, temperature: 0.5, topP: 0.95 }],
]);
let savedProfiles = new Map();
function selectProfile(name) {
  $("profile").value = name;
  $("deleteProfile").disabled = !savedProfiles.has(name);
}
function showProfiles(values, selected) {
  savedProfiles = new Map(Object.entries(values));
  const menu = $("profile");
  menu.length = 1;
  for (const name of [...presets.keys(), ...savedProfiles.keys()]) {
    const option = node("option", name);
    option.value = name;
    menu.append(option);
  }
  selectProfile(selected);
}
$("profile").onchange = () => {
  const name = $("profile").value;
  selectProfile(name);
  if (!name) return;
  const saved = savedProfiles.get(name);
  controls({
    ...defaults,
    ...presets.get(name),
    ...saved?.settings,
    ...saved?.sampling,
  });
  syncValidation();
  describeLoad();
};
for (const form of [$("load"), $("sampling")])
  form.addEventListener("input", (e) => {
    if (Object.hasOwn(defaults, e.target.id)) selectProfile("");
  });
$("saveProfile").onclick = () => {
  syncValidation();
  if (!$("load").reportValidity()) return;
  if (!$("sampling").checkValidity()) {
    $("sampling").querySelector("details").open = true;
    $("sampling").reportValidity();
    return;
  }
  $("profileName").value = "";
  $("profileDialog").returnValue = "";
  $("profileDialog").showModal();
};
$("profileDialog").onclose = () => {
  if ($("profileDialog").returnValue !== "save") return;
  const name = $("profileName").value.trim();
  const values = { settings: loading(), sampling: { ...sampling(), stop: [] } };
  action(async () =>
    showProfiles(await call("profiles", { name, values }), name),
  );
};
$("deleteProfile").onclick = () => {
  const name = $("profile").value;
  if (!savedProfiles.has(name)) return;
  const dialog = $("removeProfile");
  $("removeName").textContent = name;
  dialog.returnValue = "";
  dialog.onclose = () => {
    if (dialog.returnValue === "remove")
      action(async () => showProfiles(await call("profiles", { name }), ""));
  };
  dialog.showModal();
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
    "minP",
    "topP",
    "seed",
    "repeatPenalty",
  ])
    values[id] = +$(id).value;
  values.jsonObject = $("jsonObject").value === "true";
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
  state.catalog
    .filter((m) => m.sha256 === id)
    .map((m) => [m.name, m.quantization].filter(Boolean).join(" · "))[0] ||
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
  const values = sampling();
  const validValues = $("sampling").checkValidity();
  action(async () => {
    await call("model_load", { modelId, context: settings.context, settings });
    activeLoad = settings;
    if (historyModel !== modelId) {
      history = [];
      draft = "";
      historyModel = modelId;
    }
    navigate("chat");
    if (validValues) await save(modelId, settings, values);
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
  selectProfile("");
  controls({ ...defaults, ...data?.settings, ...data?.sampling });
  describeLoad();
  syncValidation();
}
$("load").onsubmit = (e) => {
  e.preventDefault();
  if (state.model) load(state.model.id);
};
let localQuery = null,
  query = "",
  results = null,
  selectedPin = "";
function discovery(view) {
  const form = node("form");
  form.className = "row";
  const input = node("input");
  input.id = "modelQuery";
  input.type = "search";
  input.placeholder = "Find models on Hugging Face";
  input.setAttribute("aria-label", input.placeholder);
  input.maxLength = 80;
  input.value = query;
  input.oninput = () => {
    query = input.value;
  };
  const search = node("button", "Search");
  search.disabled = input.disabled = pending || !!state.download;
  const reset = button(
    "All",
    () => {
      query = input.value = "";
      localQuery = null;
      results = null;
      render();
    },
    search.disabled,
  );
  form.append(input, search, reset);
  form.onsubmit = (e) => {
    e.preventDefault();
    const term = query.trim();
    if (!term || /(^|\s)(is:saved|is:new|under:|offline:)/i.test(term)) {
      localQuery = term.replace(/(^|\s)offline:/gi, " ").trim() || null;
      results = null;
      selectedPin = "";
      render();
      return;
    }
    action(async () => {
      try {
        results = await call("catalog_search", { query: term });
        localQuery = null;
      } catch (error) {
        if (error?.code !== "UNAVAILABLE") throw error;
        results = null;
        localQuery = term;
        $("error").textContent =
          "Hugging Face is unavailable. Showing offline matches.";
        $("error").hidden = false;
      }
      selectedPin = "";
    });
  };
  view.append(
    form,
    node(
      "small",
      "Search Hugging Face or filter offline with is:saved, is:new, under:1 (GB) or offline:Qwen. All resets filters.",
    ),
  );
  const available =
    localQuery !== null
      ? filterPins(state.catalog, state.models, localQuery)
      : (results ?? state.catalog);
  if (!available.length) {
    view.append(
      node(
        "p",
        "No compatible models found. Choose All to browse verified downloads.",
      ),
    );
    return;
  }
  const catalog = available.find((m) => m.id === selectedPin) ?? available[0];
  for (const [field, title, items] of [
    ["name", "Model", available],
    [
      "quantization",
      "Quantization",
      available.filter((m) => m.name === catalog.name),
    ],
  ]) {
    const label = node("label", title);
    const select = node("select");
    select.id = "pin-" + field;
    for (const value of new Set(items.map((m) => m[field]))) {
      const option = node("option", value || "Default");
      option.value = value || "";
      option.selected = value === catalog[field];
      select.append(option);
    }
    select.disabled = pending || !!state.download;
    select.onchange = () => {
      selectedPin = items.find((m) => m[field] === select.value).id;
      render();
      $(select.id).focus();
    };
    label.append(select);
    view.append(label);
  }
  return catalog;
}
function models(view) {
  view.append(
    node("h2", "Models"),
    node("p", "Choose a model, review the settings, then load it into memory."),
  );
  if (state.download?.kind === "import") {
    localQuery = null;
    results = null;
  }
  const catalog = discovery(view);
  if (catalog) {
    const card = node("article");
    card.append(
      node("h3", "Verified download"),
      node("b", catalog.name),
      node(
        "p",
        [
          catalog.repository,
          catalog.quantization,
          catalog.size && sizeText(catalog.size),
          catalog.license,
          catalog.downloads != null &&
            catalog.downloads + " repository downloads",
        ]
          .filter(Boolean)
          .join(" · "),
      ),
      node("small", "Revision " + catalog.revision),
      node("small", "SHA-256 " + catalog.sha256),
    );
    if (state.download) {
      const progress = node(
        "p",
        state.download.percent + "% · " + state.download.status,
      );
      progress.id = "transferProgress";
      const target = state.download.kind === "import" ? view : card;
      target.append(
        progress,
        button(
          state.download.kind === "import"
            ? "Cancel import"
            : "Cancel download",
          () => action(() => call("download_cancel"), true),
          state.download.status === "cancelling",
        ),
      );
    } else if (!state.models.some((m) => m.id === catalog.sha256))
      card.append(
        button(
          "Download",
          () => action(() => call("model_download", { catalogId: catalog.id })),
          pending,
          "primary",
        ),
      );
    else card.append(node("small", "Saved on this Mac"));
    view.append(card);
  }
  const total = state.models.reduce((sum, m) => sum + (m.bytes ?? 0), 0);
  view.append(
    node(
      "h3",
      "On this Mac" +
        (total ? " · " + state.models.length + " · " + sizeText(total) : ""),
    ),
  );
  const sorted = [...state.models].sort((a, b) =>
    modelName(a.id).localeCompare(modelName(b.id)),
  );
  for (const m of sorted) {
    const row = node("article");
    const selected = m.id === state.model?.id;
    row.append(
      node("b", modelName(m.id) + (m.bytes ? " · " + sizeText(m.bytes) : "")),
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
            if (
              window.confirm(
                "Remove the managed copy of " +
                  modelName(m.id) +
                  "? The original import stays on disk.",
              )
            )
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
      pending || state.busy || !!state.download,
    ),
  );
}
function send(retry = false) {
  if (current || pending || state.busy || state.model?.status !== "ready")
    return;
  syncValidation();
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
    retry,
    user,
    text: "",
    seq: 0,
    options,
    modelId,
    hardware: { ...state.hardware },
  };
  current = turn;
  if (!retry) {
    draft = "";
    $("composerText").value = "";
  }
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
        if (!retry && !draft) draft = content;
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
  field.setAttribute("aria-label", "Local message");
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
      "Serve OpenAI chat or Anthropic Messages, one request at a time. Remote conversations stay out of local chat.",
    ),
  );
  if (sharing) {
    view.append(
      node(
        "h3",
        sharing.certificate
          ? "Private network · HTTPS"
          : "This Mac only · HTTP",
      ),
      node("code", sharing.endpoint),
      node("small", "Shared model · " + (state.model?.id ?? "unavailable")),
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
      node("small", peakMemory(r.metrics.peakMemoryBytes)),
      node("small", "Model · " + r.modelId),
      node(
        "small",
        "Output cap " +
          r.options.maxTokens +
          " · Temperature " +
          r.options.temperature +
          (r.options.temperature === 0
            ? " · Greedy"
            : " · Top-P " +
              r.options.topP +
              " · Top-K " +
              r.options.topK +
              " · Seed " +
              r.options.seed) +
          " · Min-P " +
          r.options.minP +
          (r.options.jsonObject ? " · JSON" : "") +
          " · Repeat penalty " +
          r.options.repeatPenalty +
          " · Stop sequences " +
          r.options.stop.length,
      ),
      node("p", r.text),
    );
    view.append(card);
  }
}
let metricsText = "";
function describeActivity() {
  const running = state.busy
    ? state.source === "local"
      ? "Generating locally"
      : "API request active"
    : "";
  $("activity").textContent = [running, metricsText].filter(Boolean).join("\n");
}
function render() {
  const m = state.model,
    h = state.hardware;
  $("model").textContent = m
    ? modelName(m.id) + " · " + m.status
    : "No model loaded";
  $("status").textContent =
    (h.backend || "Idle") + "　·　" + (sharing ? "API on" : "API off");
  describeActivity();
  $("stop").hidden = !state.busy;
  $("saveProfile").disabled = pending;
  $("deleteProfile").disabled =
    pending || !savedProfiles.has($("profile").value);
  $("apply").disabled = !m || state.busy || pending || !!sharing;
  describeLoad();
  for (const b of document.querySelectorAll("[data-page]")) {
    b.classList.toggle("current", b.dataset.page === page);
    b.setAttribute("aria-current", b.dataset.page === page ? "page" : "false");
  }
  const view = $("view");
  const saved = captureControls(view).filter((c) =>
    ["address", "port", "composerText", "modelQuery"].includes(c.id),
  );
  view.replaceChildren();
  ({ models, chat, api, compare })[page](view);
  restoreControls(view, saved);
}
function describeLoad() {
  const h = state.hardware,
    m = state.model;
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
  if (m?.status === "ready" && !sharing) {
    $("active").textContent +=
      " · " + peakMemory(state.metrics.peakMemoryBytes);
  }
  if (m?.status === "ready" && h.requested) {
    const edited = Object.entries(loading()).some(
      ([key, value]) => value !== h.requested[key],
    );
    if (edited) $("active").textContent += " · Unapplied changes";
  }
}
$("load").oninput = describeLoad;
$("stop").onclick = () =>
  action(() => call("chat_cancel", { requestId: state.requestId }), true);
async function start() {
  const listen = (name, fn) => bridge.event.listen(name, (e) => fn(e.payload));
  await listen("api:refresh", async () => {
    try {
      const info = await call("api_probe");
      if (!info.enabled) sharing = null;
      await refresh();
    } catch (error) {
      fail(error);
    }
  });
  await listen("client:state", (v) => {
    const previous = state;
    state = snapshot(state, v);
    if (previous === state) return;
    if (
      previous.generation !== null &&
      state.generation !== previous.generation
    ) {
      current = sharing = historyModel = activeLoad = null;
      history = [];
      runs = [];
      draft = "";
      $("system").value = "";
      $("stops").value = "";
      $("view").replaceChildren();
    }
    if (
      $("transferProgress") &&
      state.download &&
      previous.download &&
      previous.download.status === state.download.status &&
      previous.download.percent !== state.download.percent &&
      previous.busy === state.busy &&
      previous.model?.status === state.model?.status &&
      previous.models.length === state.models.length
    ) {
      $("transferProgress").textContent =
        state.download.percent + "% · " + state.download.status;
      return;
    }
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
      if (!t.retry && !draft) draft = t.user.content;
      if ($("composerText")) $("composerText").value = draft;
      if (v.error && v.error !== "CANCELLED") fail({ code: v.error });
    } else {
      const metrics = {
        ...(v.metrics || state.metrics),
        finishReason: v.finishReason,
        promptTokens: v.promptTokens,
        completionTokens: v.completionTokens,
      };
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
  if (state.models.length === 1) await restore(state.models[0].id).catch(fail);
  showProfiles({}, "");
  await call("profiles")
    .then((values) => showProfiles(values, ""))
    .catch(fail);
  const info = await call("api_probe");
  if (info.enabled) sharing = info;
  monitor(bridge, (text) => {
    metricsText = text;
    describeActivity();
  });
  render();
}
start().catch(fail);
