const select = (selector) => document.querySelector(selector);
const sections = [...document.querySelectorAll("article section")];
const entries = [];
for (const section of sections) {
  const chapter = section.querySelector("h2").textContent;
  let item;
  for (const el of section.children) {
    if (el.matches("h2,h3")) {
      item = {
        title: el.id ? chapter + " / " + el.textContent : chapter,
        id: el.id || section.id,
        text: chapter,
      };
      entries.push(item);
    }
    if (item) item.text += " " + el.textContent;
  }
}
function link(title, id) {
  const a = document.createElement("a");
  a.href = "#" + id;
  a.textContent = title;
  return a;
}
const dialog = select("dialog");
const input = select("#query");
const results = select("#results");
function search() {
  const words = input.value.trim().toLowerCase().split(/\s+/);
  const matches = entries
    .filter((item) => words.every((w) => item.text.toLowerCase().includes(w)))
    .sort(
      (a, b) =>
        Number(b.title.toLowerCase().includes(words[0])) -
        Number(a.title.toLowerCase().includes(words[0])),
    );
  results.replaceChildren(
    ...matches.map((entry) => link(entry.title, entry.id)),
  );
  if (!matches.length)
    results.textContent = "No matches. Try a model name or API method.";
  results.scrollTop = 0;
}
const openSearch = () => {
  input.value = "";
  search();
  dialog.showModal();
  input.focus();
};
select("#search").hidden = false;
select("#search").onclick = openSearch;
select("#close").onclick = () => dialog.close();
results.onclick = (e) => {
  if (e.target.closest("a")) dialog.close();
};
input.oninput = search;
input.onkeydown = (e) => {
  if (e.key === "Enter") results.querySelector("a")?.click();
  if (e.key === "ArrowDown") {
    e.preventDefault();
    results.querySelector("a")?.focus();
  }
};
window.addEventListener("keydown", (e) => {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    openSearch();
  }
});
for (const block of document.querySelectorAll("pre")) {
  const button = document.createElement("button");
  const code = block.querySelector("code");
  code.tabIndex = 0;
  button.textContent = "Copy";
  button.setAttribute("aria-live", "polite");
  button.onclick = async () => {
    try {
      await navigator.clipboard.writeText(code.textContent);
      button.textContent = "Copied";
    } catch {
      const range = document.createRange();
      range.selectNodeContents(code);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      button.textContent = "Selected · copy manually";
    }
    setTimeout(() => (button.textContent = "Copy"), 2200);
  };
  block.prepend(button);
}
let active;
function update() {
  const section =
    sections.filter((s) => s.getBoundingClientRect().top <= 165).pop() ||
    sections[0];
  const headings = [...section.querySelectorAll("h3")];
  if (section !== active) {
    active = section;
    const title = document.createElement("b");
    title.textContent = "On this page";
    select("#toc").replaceChildren(
      title,
      ...headings.map((h) => link(h.textContent, h.id)),
    );
    for (const a of document.querySelectorAll("#chapters a")) {
      if (a.hash === "#" + section.id)
        a.setAttribute("aria-current", "location");
      else a.removeAttribute("aria-current");
    }
  }
  const current = headings
    .filter((h) => h.getBoundingClientRect().top <= 140)
    .pop();
  for (const a of document.querySelectorAll("#toc a")) {
    if (current && a.hash === "#" + current.id)
      a.setAttribute("aria-current", "location");
    else a.removeAttribute("aria-current");
  }
}
update();
window.addEventListener("scroll", update, { passive: true });
window.addEventListener("resize", update);

// Animate only the visible diagram. All stages are illustrative and offline.
const flow = select(".flow"),
  play = select("#play"),
  packet = select("#packet");
const stages = {
  direct: [
    "A trusted app sends a prompt over private HTTPS.",
    "OIN Node checks access and calls the loaded model.",
    "The Mac generates text locally.",
    "The answer streams back to the app.",
  ],
  local: [
    "An app on this Mac sends a prompt to 127.0.0.1.",
    "OIN Node checks the session token on this Mac.",
    "The loaded model generates text locally.",
    "The answer streams back over loopback HTTP.",
  ],
};
const reduced = matchMedia("(prefers-reduced-motion: reduce)");
let running = !reduced.matches,
  visible = false,
  elapsed = 0,
  last = 0,
  frame;
function draw() {
  const mode = flow.dataset.mode;
  const path = select("#direct-path");
  const pos = elapsed / 10000;
  const step = pos < 0.22 ? 0 : pos < 0.44 ? 1 : pos < 0.6 ? 2 : 3;
  const progress = pos < 0.44 ? pos / 0.44 : pos < 0.6 ? 1 : (1 - pos) / 0.4;
  const pt = path.getPointAtLength(path.getTotalLength() * progress);
  packet.setAttribute("cx", pt.x);
  packet.setAttribute("cy", pt.y);
  packet.setAttribute("fill", step === 3 ? "#65d6dc" : "#daff74");
  const label = step + 1 + " / 4 · " + stages[mode][step];
  if (select("#phase").textContent !== label)
    select("#phase").textContent = label;
}
function tick(now) {
  if (last) elapsed = (elapsed + Math.min(100, now - last)) % 10000;
  last = now;
  draw();
  frame = requestAnimationFrame(tick);
}
function syncFlow() {
  cancelAnimationFrame(frame);
  last = 0;
  play.textContent = running ? "Pause" : "Play";
  draw();
  if (running && visible && !document.hidden)
    frame = requestAnimationFrame(tick);
}
play.hidden = false;
play.onclick = () => {
  running = !running;
  syncFlow();
};
for (const b of flow.querySelectorAll("[data-view]"))
  b.onclick = () => {
    flow.dataset.mode = b.dataset.view;
    select("#transport").textContent = b.dataset.view === "local" ? "HTTP" : "HTTPS";
    elapsed = 0;
    for (const other of flow.querySelectorAll("[data-view]"))
      other.setAttribute("aria-pressed", String(other === b));
    select("#flow-title").textContent = stages[flow.dataset.mode].join(" ");
    syncFlow();
  };
new IntersectionObserver(([entry]) => {
  visible = entry.isIntersecting;
  syncFlow();
}).observe(flow);
document.addEventListener("visibilitychange", syncFlow);
reduced.addEventListener("change", () => {
  running = !reduced.matches;
  syncFlow();
});
syncFlow();
