// Exercise the actual packaged JS with a deterministic IPC boundary. No network.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
const ui = new URL("../../ui/", import.meta.url);
const dom = new JSDOM(readFileSync(new URL("index.html", ui), "utf8"));
globalThis.window = dom.window;
globalThis.document = window.document;
const $ = (id) => document.getElementById(id);
const flush = () => new Promise((resolve) => setImmediate(resolve));
let state = {
  generation: 1,
  revision: 1,
  model: null,
  models: [{ id: "abc" }],
  catalog: [{ id: "a", sha256: "xyz", name: "test" }],
  hardware: {},
  metrics: {},
  busy: false,
};
const events = {},
  calls = [];
let release;
const profiles = {};
function publish(change) {
  state = { ...state, ...change, revision: state.revision + 1 };
  events["client:state"](state);
}
window.__TAURI__ = {
  event: { listen: (n, f) => (events[n] = (v) => f({ payload: v })) },
  core: {
    invoke: async (n, a) => {
      calls.push([n, a]);
      switch (n) {
        case "client_snapshot":
          return state;
        case "profiles":
          if (a.values) profiles[a.name] = a.values;
          else if (a.name) delete profiles[a.name];
          return profiles;
        case "catalog_search":
          if (a.query === "Offline") throw { code: "UNAVAILABLE" };
          return state.catalog.filter((m) => m.name.includes(a.query));
        case "api_probe":
          return { enabled: false };
        case "model_preferences":
          return a.settings
            ? null
            : {
                settings: { threads: 3 },
                sampling: {
                  seed: 12,
                  temperature: Math.fround(0.7),
                  topP: Math.fround(0.9),
                  repeatPenalty: Math.fround(1.13),
                },
              };
        case "model_load":
          publish({
            model: { id: a.modelId, status: "ready" },
            hardware: { ...a.settings, gpuLayers: 29 },
          });
          return;
        case "model_pick":
          return { selectionId: "pick" };
        case "model_import":
        case "model_download": {
          const kind = n === "model_import" ? "import" : "download";
          publish({ download: { kind, percent: 10, status: kind + "ing" } });
          await new Promise((r) => (release = r));
          return;
        }
        case "download_cancel":
          publish({ download: null });
          release();
          return;
        case "chat_start":
          if (a.messages.at(-1).content === "<|")
            throw { code: "INVALID_MESSAGES" };
          publish({ busy: true, source: "local", requestId: a.requestId });
          return;
        default:
          throw Error("Unexpected command " + n);
      }
    },
  },
};
$("confirm").showModal = () =>
  queueMicrotask(() => {
    $("confirm").returnValue = "accept";
    $("confirm").onclose();
  });
await import(new URL("app.js", ui));
await flush();
const button = (t) =>
  [...document.querySelectorAll("button")].find((b) =>
    b.textContent.includes(t),
  );
async function click(t) {
  const b = button(t);
  assert.ok(b && !b.disabled, t);
  b.click();
  await flush();
}
function type(value) {
  $("composerText").value = value;
  $("composerText").oninput();
}
function complete(answer) {
  const id = { requestId: state.requestId, generation: 1 };
  events["chat:token"]({ ...id, sequence: 1, text: answer });
  publish({ busy: false, source: null, requestId: null });
  events["chat:done"]({
    ...id,
    finishReason: "stop",
    promptTokens: 15,
    completionTokens: 2,
    metrics: { durationMs: 99, peakMemoryBytes: 104857600 },
  });
}
test("desktop workflow with simulated IPC", async (t) => {
  await t.test(
    "cancel a download and an import while the command is pending",
    async () => {
      for (const [start, cancel] of [
        ["Download", "Cancel download"],
        ["Import local", "Cancel import"],
      ]) {
        await click(start);
        const original = button(cancel);
        publish({ download: { ...state.download, percent: 80 } });
        assert.equal(button(cancel), original);
        await click(cancel);
        assert.equal(state.download, null);
      }
      assert.equal(calls.filter(([n]) => n === "download_cancel").length, 2);
    },
  );
  await t.test(
    "restore preferences, validate UTF-8 stops and recover rejected drafts",
    async () => {
      assert.equal($("threads").value, "3");
      assert.equal($("seed").value, "12");
      assert.equal($("temperature").value, "0.7");
      assert.equal($("topP").value, "0.9");
      assert.equal($("repeatPenalty").value, "1.13");
      assert.ok($("sampling").checkValidity());
      await click("Load");
      type("<|");
      await click("Send");
      assert.equal($("composerText").value, "<|");
      $("stops").value = "ş".repeat(65);
      type("First");
      await click("Send");
      assert.ok($("stops").validationMessage);
      $("stops").value = "END";
      $("system").value = "Local instructions";
      await click("Send");
      complete("One");
      assert.match($("view").textContent, /15 input tokens/);
    },
  );
  await t.test(
    "two turns, retry with unsent draft and per-response comparison",
    async () => {
      type("Second");
      await click("Send");
      complete("Two");
      type("Unsent");
      await click("Retry");
      complete("Revised");
      const requests = calls.filter(([n]) => n === "chat_start");
      assert.deepEqual(
        requests.at(-1)[1].messages.map((m) => m.content),
        ["Local instructions", "First", "One", "Second"],
      );
      assert.equal($("composerText").value, "Unsent");
      assert.doesNotMatch($("view").textContent, /Two/);
      const saved = JSON.stringify(
        calls.filter(([n]) => n === "model_preferences"),
      );
      assert.doesNotMatch(saved, /Local instructions|END|Second|Revised/);
      await click("Compare runs");
      assert.equal(document.querySelectorAll("#view article").length, 2);
      assert.match($("view").textContent, /100 MiB/);
      await click("Local chat");
      await click("New chat");
      assert.equal(document.querySelectorAll(".message").length, 0);
    },
  );
});

test("profile changes restore settings without storing private fields", async () => {
  $("profile").value = "Fast";
  $("profile").onchange();
  assert.equal($("temperature").value, "0");
  $("profile").value = "Quality";
  $("profile").onchange();
  assert.equal($("context").value, "4096");
  $("jsonObject").value = "true";
  $("minP").value = "0.05";
  $("stops").value = "private stop";
  $("sampling").oninput();
  assert.ok($("stops").validationMessage);
  $("stops").value = "";
  $("system").value = "private system";
  $("profileName").value = "My JSON";
  $("profileDialog").returnValue = "save";
  $("profileDialog").onclose();
  await flush();
  assert.doesNotMatch(JSON.stringify(profiles), /private/);
  $("reset").click();
  $("profile").value = "My JSON";
  $("profile").onchange();
  assert.equal($("jsonObject").value, "true");
  assert.equal($("minP").value, "0.05");
  $("removeProfile").showModal = () => {
    $("removeProfile").returnValue = "remove";
    $("removeProfile").onclose();
  };
  $("deleteProfile").click();
  await flush();
  assert.deepEqual(profiles, {});
});
test("model search, quantization selection and download target", async () => {
  publish({
    catalog: ["Q4", "Q8"].map((q) => ({
      id: q,
      name: "Example",
      quantization: q,
      sha256: q,
    })),
  });
  await click("Models");
  $("modelQuery").value = "Example";
  $("modelQuery").oninput();
  await click("Search");
  $("pin-quantization").value = "Q8";
  $("pin-quantization").onchange();
  await click("Download");
  assert.equal(
    calls.filter(([n]) => n === "model_download").at(-1)[1].catalogId,
    "Q8",
  );
  await click("Cancel download");
  $("modelQuery").value = "Missing";
  $("modelQuery").oninput();
  await click("Search");
  assert.match($("view").textContent, /No compatible models/);
  await click("All");
  assert.equal($("modelQuery").value, "");
});

test("offline filters, storage totals and search recovery", async () => {
  publish({
    catalog: [
      {
        id: "a",
        sha256: "abc",
        size: 500000000,
        name: "Offline model",
        quantization: "Q4",
      },
      {
        id: "b",
        sha256: "def",
        size: 1500000000,
        name: "Other",
        quantization: "Q8",
      },
    ],
    models: [{ id: "abc", bytes: 500000000 }],
  });
  const count = () => calls.filter(([n]) => n === "catalog_search").length;
  const before = count();
  for (const [q, expected] of [
    ["is:saved", "Offline model"],
    ["is:new", "Other"],
    ["under:1", "Offline model"],
    ["offline:q8", "Other"],
  ]) {
    $("modelQuery").value = q;
    $("modelQuery").oninput();
    await click("Search");
    assert.equal($("pin-name").value, expected);
  }
  assert.equal(count(), before);
  assert.match($("view").textContent, /On this Mac · 1 · 500 MB/);
  $("modelQuery").value = "Offline";
  $("modelQuery").oninput();
  await click("Search");
  assert.equal($("pin-name").value, "Offline model");
  assert.equal($("error").hidden, false);
});
