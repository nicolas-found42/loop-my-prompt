"use strict";
const $ = (id) => document.getElementById(id);
const send = (action, data = {}) =>
  window.ipc.postMessage(JSON.stringify({ action, ...data }));
const icons = {
  diagonal: "M5 19 18 6M7 6h11v11",
  brain:
    "M12 5a3 3 0 0 0-6-.2 4 4 0 0 0-2.6 6.1 4 4 0 0 0 1.8 7 3.5 3.5 0 0 0 6.8.6ZM12 5a3 3 0 0 1 6-.2 4 4 0 0 1 2.6 6.1 4 4 0 0 1-1.8 7 3.5 3.5 0 0 1-6.8.6M7.5 9c0 2 2.5 3 4.5 3m0 4c2 0 4-1.5 4-3.5",
  lab: "M9 3h6m-5 0v6L4 19q-1 2 2 2h12q3 0 2-2L14 9V3M8 14h8",
  signal: "M4 19v-4M9 19v-8M14 19V7M19 19V3",
  alert: "M12 7v6m0 3v.5M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0",
  check: "M4 12l5 5L20 6",
  next: "m9 5 7 7-7 7",
  cloud: "M6 19a5 5 0 0 1-.8-9.94A7 7 0 0 1 18.8 10a4.5 4.5 0 0 1-.3 9Z",
  chevrons: "m7 9 5-5 5 5 M7 15l5 5 5-5",
  history: "M3 4v6h6 M4 9a9 9 0 1 1 1 9 M12 7v5l3 2",
  plus: "M5 12h14M12 5v14",
  edit: "M12 4H6a3 3 0 0 0-3 3v11a3 3 0 0 0 3 3h11a3 3 0 0 0 3-3v-6M16.8 3.5a2.6 2.6 0 0 1 3.7 3.7L12 15.7 7.5 16.5l.8-4.5Z",
  paste:
    "M9 5H6a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-3 M9 3h6v4H9Z",
  x: "M6 6l12 12M18 6 6 18",
  pen: "m4 14 11.5-11.5a2 2 0 0 1 3 0l3 3a2 2 0 0 1 0 3L10 20l-8 2ZM13 5l6 6",
  code: "m7 6-6 6 6 6m10-12 6 6-6 6M14 3l-4 18",
  search: "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0Zm-2 5 6 6",
  loop: "M12 12C15 7 16 6.5 18 6.5c6.5 0 6.5 11 0 11C13 17.5 11 6.5 6 6.5c-6.5 0-6.5 11 0 11 2 0 3-1 6-5.5Z",
  copy: "M11 8h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-8a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2ZM15 5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h1",
  refresh:
    "M20 5v5h-5M4 19v-5h5M4 9A8.5 8.5 0 0 1 20 10M4 14a8.5 8.5 0 0 0 16 1",
  back: "M9 5 3 11l6 6M3 11h12a6 6 0 0 1 6 6v2",
  down: "m6 9 6 6 6-6",
  lock: "M6 10h12a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1ZM8 10V7a4 4 0 0 1 8 0v3",
};
for (const node of document.querySelectorAll("[data-icon]")) {
  node.innerHTML =
    '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="' +
    icons[node.dataset.icon] +
    '"/></svg>';
}

// Project a curved, ribbed band onto a transparent canvas once. Far sections
// are painted first so the crossing has a real over/under relationship.
function drawLoop(canvas) {
  const ctx = canvas.getContext("2d");
  ctx.translate(canvas.width / 2, canvas.height / 2);
  ctx.scale(3, 3);
  ctx.rotate(-0.315);
  const { sin, cos, PI } = Math;
  const steps = 300,
    ribs = 48;
  const ring = (i) => {
    const t = (i * 2 * PI) / steps,
      x = 137 * cos(t),
      y = 56 * sin(2 * t),
      z = 80 * sin(t);
    const dx = -137 * sin(t),
      dy = 112 * cos(2 * t),
      len = Math.hypot(dx, dy);
    const a = 0.5 * t + 0.18 * sin(3 * t) + 0.47;
    const pts = [];
    for (let r = 0; r <= ribs; r++) {
      const u = (2 * PI * r) / ribs;
      const w = 35 * cos(u) * cos(a) - 15 * sin(u) * sin(a);
      const h = 35 * cos(u) * sin(a) + 15 * sin(u) * cos(a);
      pts.push([x - (w * dy) / len, y + (w * dx) / len, z + h]);
    }
    return pts;
  };
  const mesh = Array.from({ length: steps + 1 }, (_, i) => ring(i));
  const faces = [];
  for (let i = 0; i < steps; i++) {
    for (let r = 0; r < ribs; r++) {
      const a = mesh[i][r],
        b = mesh[i + 1][r],
        c = mesh[i + 1][r + 1],
        d = mesh[i][r + 1];
      const [x, y, z] = a,
        dx = b[0] - x,
        dy = b[1] - y,
        dz = b[2] - z,
        ex = d[0] - x,
        ey = d[1] - y,
        ez = d[2] - z;
      let nx = dy * ez - dz * ey,
        ny = dz * ex - dx * ez,
        nz = dx * ey - dy * ex;
      if (nz >= 0) continue;
      const magnitude = -Math.hypot(nx, ny, nz);
      nx /= magnitude;
      ny /= magnitude;
      nz /= magnitude;
      const key = Math.max(0, -0.35 * nx - 0.64 * ny + 0.68 * nz);
      const rim = Math.pow(1 - nz, 2);
      const light = Math.min(1, 0.24 + 0.84 * key + 0.46 * rim);
      const shadow = z < 0 ? 1 - 0.7 * Math.exp(-(x * x + y * y) / 4700) : 1;
      const gloss = Math.pow(key, 9);
      const red = (115 + 182 * light) * shadow,
        green = (19 + 64 * light ** 2 + 99 * gloss) * shadow,
        blue = (5 + 16 * light + 120 * gloss) * shadow;
      const color = (factor) =>
        "rgb(" +
        [red, green, blue].map((v) => Math.round(v * factor)).join(",") +
        ")";
      faces.push({
        a,
        b,
        c,
        d,
        z,
        color: color(1),
        dark: color(0.68),
        shine: color(1.16),
      });
    }
  }
  faces.sort((a, b) => a.z - b.z);
  for (const { a, b, c, d, color, dark, shine } of faces) {
    ctx.beginPath();
    ctx.moveTo(a[0], a[1]);
    ctx.lineTo(b[0], b[1]);
    ctx.lineTo(c[0], c[1]);
    ctx.lineTo(d[0], d[1]);
    ctx.closePath();
    ctx.fillStyle = ctx.strokeStyle = color;
    ctx.lineWidth = 0.68;
    ctx.fill();
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(a[0], a[1]);
    ctx.lineTo(b[0], b[1]);
    ctx.strokeStyle = dark;
    ctx.lineWidth = 0.88;
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(a[0] * 0.63 + d[0] * 0.37, a[1] * 0.63 + d[1] * 0.37);
    ctx.lineTo(b[0] * 0.63 + c[0] * 0.37, b[1] * 0.63 + c[1] * 0.37);
    ctx.strokeStyle = shine;
    ctx.lineWidth = 0.6;
    ctx.stroke();
  }
}
drawLoop($("ribbon"));

const examples = {
  writing:
    "Write a short launch email for our new calendar app. Keep it friendly, mention shared schedules and time zone support, and stay under 120 words.",
  coding:
    "Fix our CSV exporter so it handles names containing commas or quotation marks. Keep the existing column order and don’t add any dependencies.",
  research:
    "Compare three ways a small team can reduce meeting time. Use published research, cite the sources and summarize the trade-offs in a table.",
};
const providers = new Map([["ollama-cloud", "Ollama Cloud"]]);
const catalogs = new Map();
let activeProvider = "ollama-cloud",
  catalogRevision = 0,
  savedModel = "",
  model = "";
const providerName = () => providers.get(activeProvider);
const modelName = (id) => id.split("::").at(-1);
const modelLabel = (id) =>
  (id.includes("::") ? providers.get(id.split("::")[0]) + " · " : "") +
  modelName(id);
let sequence = 0,
  running = null,
  current = null,
  records = [],
  toastTimer,
  copyTimer;
const source = $("source");
const value = () => source.value;
const busy = () => running !== null;
const defaultTitle = $("emptyTitle").textContent;
const defaultHint = $("hint").innerText;
function notice(message) {
  clearTimeout(toastTimer);
  $("toast").title = $("toast").textContent = message;
  $("toast").hidden = false;
  toastTimer = setTimeout(() => ($("toast").hidden = true), 3200);
}
function controls() {
  const words = value().match(/\S+/gu)?.length || 0;
  $("count").textContent = words + " word" + (words === 1 ? "" : "s");
  $("examples").hidden = !!words;
  $("lockHint").hidden = !words || busy();
  $("run").querySelector("i").hidden = busy();

  $("clear").hidden = !value() || busy();
  $("paste").hidden = !!value() || busy();
  source.readOnly = busy();
  for (const id of [
    "new",
    "history",
    "model",
    "mode",
    "reuse",
    "lock",
    "privacy",
  ])
    $(id).disabled = busy();
  $("reasoning").disabled = busy() || loadingReasoning || !model;
  $("run").disabled = loadingReasoning && !busy();
  $("run").classList.toggle("stop", busy());
  $("runLabel").textContent = busy()
    ? "Stop"
    : current
      ? "Rewrite again"
      : "Rewrite prompt";
  document.querySelector("kbd").textContent = busy() ? "esc" : "⌘ ↵";
  $("copy").disabled = !current;
  reviewControls();
  $("empty").classList.toggle("busy", busy());
}
function empty(title = defaultTitle, hint = defaultHint, retry = false) {
  current = null;
  $("empty").hidden = false;
  $("art").hidden = retry;
  $("retryIcon").hidden = !retry;
  $("emptyTitle").textContent = title;
  $("hint").innerText = hint;
  $("retry").hidden = !retry;
  $("outputTitle").textContent = "Rewritten prompt";
  $("result").hidden = $("outputTools").hidden = true;
  $("answer").textContent = "";
  $("reasons").replaceChildren();
  controls();
}
function setSource(text) {
  locks = [];
  source.value = text;
  source.scrollTop = 0;
  empty();
  source.focus();
}
source.oninput = () => {
  if (!busy()) {
    locks = locks.filter((l) => value().includes(l));
    empty();
  }
};
for (const b of document.querySelectorAll("[data-example]"))
  b.onclick = () => setSource(examples[b.dataset.example]);
$("paste").onclick = () => send("paste");
$("clear").onclick = () => {
  source.focus();
  source.select();
  if (!document.execCommand("delete")) setSource("");
};
$("copy").onclick = () => {
  if (current) {
    send("copy", { text: current.prompt });
  }
};
$("reuse").onclick = () => setSource(current.prompt);
$("new").onclick = () => {
  if (busy()) return;
  if (!current && value().trim()) remember({ source: value() });
  setSource("");
};

function showPanel(id, opener) {
  const dialog = $(id);
  dialog.onclose = () => $(opener).setAttribute("aria-expanded", "false");
  dialog.onclick = (e) => {
    const r = dialog.getBoundingClientRect();
    if (
      e.clientX < r.left ||
      e.clientX > r.right ||
      e.clientY < r.top ||
      e.clientY > r.bottom
    )
      dialog.close();
  };
  if (id === "picker" || id === "reasoningPanel" || id === "recent") {
    const place = () =>
      (dialog.style.right =
        Math.max(
          12,
          Math.min(
            innerWidth - dialog.offsetWidth - 12,
            innerWidth - $(opener).getBoundingClientRect().right,
          ),
        ) + "px");
    place();
    window.addEventListener("resize", place);
    dialog.addEventListener(
      "close",
      () => window.removeEventListener("resize", place),
      { once: true },
    );
  }
  dialog.showModal();
  window.dispatchEvent(new Event("resize"));
  $(opener).setAttribute("aria-expanded", "true");
}
function item(tag, text) {
  const el = document.createElement(tag);
  el.textContent = text;
  return el;
}
function remember(record) {
  records = [record, ...records.filter((r) => r !== record)].slice(0, 20);
}
function historyList() {
  $("entries").replaceChildren();
  $("forget").hidden = !records.length;
  if (!records.length)
    $("entries").append(
      item(
        "p",
        "Your last 20 rewrites and drafts will appear here until you quit.",
      ),
    );
  for (const rec of records) {
    const button = document.createElement("button");
    button.append(
      item("span", rec.source.trim().replace(/\s+/g, " ")),
      item("small", rec.model ? modelCredit(rec) : "Draft"),
    );
    button.onclick = () => {
      if (!current && value().trim() && rec.source !== value())
        remember({ source: value() });
      $("recent").close();
      setSource(rec.source);
      locks = [...(rec.locks || [])];
      if (rec.prompt) render(rec);
      else controls();
    };
    $("entries").append(button);
  }
}
$("history").onclick = () => {
  historyList();
  showPanel("recent", "history");
};
$("forget").onclick = () => {
  records = [];
  historyList();
};

let revision = 0,
  loadingReasoning = false,
  options = { values: [] },
  override = null;
function levelName(v) {
  if (v === false || v === "none") return "Off";
  if (v === true) return "On";
  if (v == null) return "Default";
  if (v === "xhigh") return "Extra high";
  return v[0].toUpperCase() + v.slice(1);
}
function requestReasoning() {
  if (!model) return;
  override = null;
  options = { values: [] };
  loadingReasoning = true;
  reasoningMenu();
  controls();
  send("reasoning", { model, revision: ++revision });
}
function reasoningMenu() {
  const list = $("levels");
  list.replaceChildren();
  const value = override ?? options.default;
  const label = loadingReasoning ? "Loading…" : levelName(value);
  $("level").textContent = label;
  $("reasoning").title = "Reasoning for " + modelLabel(model) + " · " + label;
  $("reasoningModel").title = $("reasoningModel").textContent =
    modelLabel(model);
  $("refreshReasoning").disabled = loadingReasoning || !model;
  if (loadingReasoning) {
    list.append(item("p", "Checking reasoning options…"));
    return;
  }
  const levels = [...options.values];
  if (levels.length && options.default == null) levels.unshift(null);
  for (const level of levels) {
    const active = level === (value ?? null);
    const b = item("button", levelName(level));
    b.setAttribute("aria-pressed", String(active));
    if (active) b.className = "active";
    if (level != null && level === options.default)
      b.append(item("small", "Default"));
    b.append(item("span", active ? "✓" : ""));
    b.onclick = () => {
      override = level === options.default ? null : level;
      send("remember", { model, think: override });
      $("reasoningPanel").close();
      reasoningMenu();
    };
    list.append(b);
  }
  if (options.note) list.append(item("p", options.note));
  if (options.error) {
    list.append(
      item(
        "p",
        "Couldn’t load reasoning options. Rewrites will use the model default.",
      ),
    );
    const retry = item("button", "Try again");
    retry.className = "link";
    retry.onclick = () => {
      $("reasoningPanel").close();
      requestReasoning();
    };
    list.append(retry);
  }
}
$("refreshReasoning").onclick = requestReasoning;
$("reasoning").onclick = () => {
  showPanel("reasoningPanel", "reasoning");
  $("levels").querySelector(".active")?.focus();
};
$("reasoningPanel").onkeydown = (e) => {
  const buttons = [...$("levels").querySelectorAll("button")];
  if (!buttons.length || !["ArrowUp", "ArrowDown"].includes(e.key)) return;
  e.preventDefault();
  const i = buttons.indexOf(document.activeElement);
  buttons[
    (i + (e.key === "ArrowDown" ? 1 : -1) + buttons.length) % buttons.length
  ].focus();
};
function modelCredit(rec) {
  return (
    modelLabel(rec.model) +
    (rec.level != null ? " · " + levelName(rec.level) : "")
  );
}

function showSelection() {
  const catalog = catalogs.get(activeProvider);
  $("modelName").textContent = modelName(model) || "Choose model";
  $("modelName").title = model ? modelLabel(model) : providerName();
  $("connection").textContent = catalog?.loading
    ? "Connecting to " + providerName() + "…"
    : catalog?.error
      ? providerName() + " unavailable"
      : providerName();
  $("dot").className = catalog?.loading ? "" : catalog?.error ? "error" : "ok";
  $("refreshError").hidden = !catalog?.error;
  controls();
}

function modelList() {
  const {
    names = [],
    error,
    loading,
  } = catalogs.get($("provider").value) || {};
  $("refresh").disabled = !!loading;
  const q = $("search").value.toLowerCase().trim();
  const list = $("models");
  const focusedModel = list.contains(document.activeElement)
    ? document.activeElement.dataset.model
    : null;
  list.replaceChildren();
  if (loading && !names.length) {
    list.append(item("p", "Refreshing models…"));
    return;
  }
  if (error) list.append(item("p", error));
  const visible = names.filter((s) => modelName(s).toLowerCase().includes(q));
  if (!visible.length && !error) list.append(item("p", "No matching models."));
  for (const name of visible) {
    const b = item("button", modelName(name));
    b.dataset.model = name;
    b.setAttribute("aria-pressed", String(name === model));
    if (name === model) {
      b.className = "active";
      b.append(item("span", "✓"));
    }
    b.onclick = () => {
      activeProvider = $("provider").value;
      savedModel = model = name;
      showSelection();
      send("select", { model });
      requestReasoning();
      $("picker").close();
    };
    list.append(b);
    if (name === focusedModel) b.focus({ preventScroll: true });
  }
}
$("provider").onchange = () => {
  $("search").value = "";
  refresh($("provider").value);
};
$("model").onclick = () => {
  $("provider").value = activeProvider;
  $("search").value = "";
  refresh(activeProvider, true);
  showPanel("picker", "model");
  $("search").focus();
  $("models").querySelector(".active")?.scrollIntoView({ block: "nearest" });
};
$("search").oninput = modelList;
$("picker").onkeydown = (e) => {
  if (e.target === $("provider")) return;
  const buttons = [...$("models").querySelectorAll("button")];
  const i = buttons.indexOf(document.activeElement);
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault();
    (buttons[i + (e.key === "ArrowDown" ? 1 : -1)] || $("search")).focus();
  }
  if (e.key === "Enter" && e.target === $("search")) {
    e.preventDefault();
    buttons[0]?.click();
  }
};
function refresh(provider, background = false) {
  const key = provider || activeProvider;
  if (catalogs.get(key)?.loading) return modelList();
  const revision = ++catalogRevision;
  const names = background ? catalogs.get(key)?.names : undefined;
  catalogs.set(key, { loading: true, revision, names, background });
  if (key === activeProvider && !background) showSelection();
  modelList();
  send("models", { provider, revision });
}
$("refresh").onclick = () => refresh($("provider").value);
$("refreshError").onclick = () => refresh(activeProvider);

// Only a provisional view during streaming. Rust supplies the canonical draft.
function preview(text) {
  const body = text
    .replace(/\r\n?/g, "\n")
    .trim()
    .replace(/^(?:#{1,6}\s*|\*\*)?Rewritten prompt(?:\*\*)?:?[ \t]*\n+/i, "");
  const opening = body.match(/^(`{3,}|~{3,})[^\n]*\n/);
  if (!opening) return "";
  return body
    .slice(opening[0].length)
    .split(new RegExp("^" + opening[1] + "[ \t]*$", "m"))[0];
}
function render(rec) {
  current = rec;
  $("empty").hidden = true;
  $("result").hidden = $("outputTools").hidden = false;
  $("outputTitle").textContent = rec.plain
    ? "Model response"
    : "Rewritten prompt";
  $("answer").textContent = rec.prompt;
  $("explanation").hidden = !rec.notes;
  $("explanation").open = true;
  $("reasons").replaceChildren();
  if (rec.notes) {
    for (const line of rec.notes.split(/\n(?=\s*(?:[-*•]|\d+[.)])\s+)/)) {
      const li = document.createElement("li");
      line
        .replace(/^\s*(?:[-*•]|\d+[.)])\s+/, "")
        .split(/\*\*(.+?)\*\*/g)
        .forEach((part, i) => {
          li.append(
            i % 2 ? item("strong", part) : document.createTextNode(part),
          );
        });
      $("reasons").append(li);
    }
  }
  $("reuse").hidden = !!rec.plain;
  $("credit").textContent = modelCredit(rec);
  $("result").scrollTop = 0;
  controls();
}
function run() {
  if (busy()) {
    send("cancel");
    running = null;
    if (current) {
      remember(current);
      render(current);
      return;
    }
    empty("Rewrite stopped", "Your original prompt is still here.", true);
    return;
  }
  if (!value().trim()) {
    notice("Enter a prompt or choose an example.");
    source.focus();
    return;
  }
  if (!model) {
    $("model").click();
    return;
  }
  if (loadingReasoning) return;
  const request = {
    id: ++sequence,
    model,
    source: value(),
    mode: $("mode").value,
    locks: [...locks],
  };
  if (override != null) request.think = override;
  running = { ...request, level: override ?? options.default };
  empty("Rewriting your prompt…", modelCredit(running));
  send("rewrite", request);
}
$("run").onclick = $("retry").onclick = run;
document.addEventListener("keydown", (e) => {
  if (e.isComposing || document.querySelector("dialog[open]")) return;
  if (e.metaKey && e.key === "Enter" && !busy()) {
    e.preventDefault();
    run();
  }
  if (e.metaKey && e.key.toLowerCase() === "n") {
    e.preventDefault();
    $("new").click();
  }
  if (e.key === "Escape" && busy()) run();
});
$("bar").onmousedown = (e) => {
  if (e.button === 0 && !e.target.closest("button"))
    send(e.detail === 2 ? "zoom" : "drag");
};
window.receive = (msg) => {
  if (msg.id !== undefined && msg.id !== running?.id) return;
  switch (msg.kind) {
    case "intensity":
      $("mode").value = msg.mode;
      reviewControls();
      break;
    case "labProgress":
      if (labState.in_flight) {
        labProgress = msg.message;
        if ($("labProgress")) $("labProgress").textContent = labProgress;
      }
      break;
    case "lab": {
      labState = msg.state || {};
      labError = msg.error;
      const runningCheck = !!labState.in_flight;
      if (!runningCheck) labProgress = "";
      $("lab").classList.toggle("checking", runningCheck);
      $("lab").title =
        labError ||
        (runningCheck
          ? "Testing a writing improvement in the background"
          : "View automatic writing improvements");
      if ($("sheet").open && screenName === "Improvements") {
        const scroll = content.scrollTop;
        const expanded = new Set(
          [...content.querySelectorAll("details[open]")].map(
            (d) => d.dataset.at,
          ),
        );
        openLab($("sheet").dataset.tab);
        for (const d of content.querySelectorAll("details"))
          d.open = expanded.has(d.dataset.at);
        content.scrollTop = scroll;
      }
      break;
    }
    case "draft":
      render({ ...running, ...msg.draft, hash: msg.hash });
      break;
    case "phase":
      running.phase = msg.message;
      reviewControls();
      break;
    case "providers": {
      const initial = catalogs.get(activeProvider);
      catalogs.clear();
      providers.clear();
      $("provider").replaceChildren();
      for (const { id, label } of msg.items) {
        providers.set(id, label);
        $("provider").add(new Option(label, id));
      }
      activeProvider = $("provider").value = msg.selected;
      catalogs.set(activeProvider, initial);
      showSelection();
      modelList();
      break;
    }
    case "models": {
      const provider = msg.provider || activeProvider;
      if (
        msg.revision != null &&
        catalogs.get(provider)?.revision !== msg.revision
      )
        return;
      const previous = catalogs.get(provider);
      catalogs.set(provider, { names: msg.names, error: msg.error });
      if (provider === activeProvider) {
        if (msg.saved) savedModel = msg.saved;
        // Browsing the catalog must not interrupt a user selecting a level.
        const unchanged = previous?.background && msg.names?.includes(model);
        if (msg.names && !busy() && !unchanged) {
          const preferred = model || savedModel;
          if (provider === "ollama-cloud") {
            model = [
              preferred,
              "glm-5.3-flash",
              "gemma4:31b",
              msg.names[0],
            ].find((m) => msg.names.includes(m));
          } else {
            // Never silently replace a missing choice with a potentially paid model.
            model = msg.names.includes(preferred) ? preferred : "";
          }
          if (preferred && preferred !== model)
            notice(
              model
                ? "Model unavailable. Check the new selection."
                : "Model unavailable. Choose another model.",
            );
          if (model) requestReasoning();
          else {
            loadingReasoning = false;
            override = null;
            options = { values: [] };
            reasoningMenu();
          }
        }
        showSelection();
      }
      if (provider === $("provider").value) modelList();
      break;
    }
    case "reasoning": {
      if (msg.model !== model || msg.revision !== revision) return;
      loadingReasoning = false;
      options = msg.options ?? { values: [], error: msg.error };
      override = options.values.includes(msg.saved) ? msg.saved : null;
      reasoningMenu();
      controls();
      break;
    }
    case "stream": {
      const draft = preview(msg.text);
      if (draft) {
        $("empty").hidden = true;
        $("result").hidden = false;
        $("explanation").hidden = true;
        $("answer").textContent = draft;
      }
      break;
    }
    case "done":
      finishReview(msg.result);
      break;
    case "failed":
      running = null;
      if (current) {
        render(current);
        notice(msg.error);
        return;
      }
      empty("Couldn’t rewrite this prompt", msg.error, true);
      break;
    case "notice":
      notice(msg.text);
      break;
    case "paste":
      if (!busy() && !value()) setSource(msg.text);
      break;
    case "copied":
      record("copied");
      clearTimeout(copyTimer);
      $("copy").querySelector("span").textContent = "Copied";
      copyTimer = setTimeout(
        () => ($("copy").querySelector("span").textContent = "Copy"),
        1500,
      );
      break;
  }
};

let locks = [],
  labState = {},
  labError,
  labProgress = "",
  screenName = "";
const content = $("content"),
  actions = $("actions");
const node = (tag, text, cls) => {
  const n = item(tag, text);
  if (cls) n.className = cls;
  return n;
};
const add = (parent, tag, text, cls) => {
  const n = node(tag, text, cls);
  parent.append(n);
  return n;
};
const button = (parent, text, click, cls = "control") => {
  const b = add(parent, "button", text, cls);
  b.onclick = click;
  return b;
};
const action = (label, fn, primary = false) =>
  button(actions, label, fn, primary ? "primary" : "control");
const para = (text, parent = content, cls = "") => add(parent, "p", text, cls);
const title = (text, parent = content) => add(parent, "h3", text);
const row = (name, detail, parent = content) => {
  const r = add(parent, "div", "", "row");
  add(r, "strong", name);
  add(r, "span", detail);
  return r;
};
function quote(parent, label, text) {
  const b = add(parent, "blockquote", "");
  if (label) add(b, "small", label);
  b.append(document.createTextNode(text || "Removed"));
}
function pair(parent, l, r, a, b) {
  const p = add(parent, "div", "", "pair");
  quote(p, l, a);
  quote(p, r, b);
}
function closeSheet() {
  $("sheet").close();
}
$("closeSheet").onclick = closeSheet;
function sheet(name) {
  screenName = name;
  $("sheet").dataset.view = name;
  delete $("sheet").dataset.tab;
  $("sheetTitle").textContent = name;
  for (const el of [content, actions, $("tabs")]) el.replaceChildren();
  content.scrollTop = 0;
  if (!$("sheet").open) $("sheet").showModal();
}
const usageText = (u, n) =>
  n +
  " " +
  (n === 1 ? "generation" : "generations") +
  " · " +
  u.questions +
  " Jev questions in " +
  u.requests +
  " requests" +
  (u.requests
    ? " · OpenCode Go reported $" +
      u.cost.toFixed(6) +
      (u.cost === 0 ? " (plan usage may apply)" : "")
    : "");
function record(event, rec = current) {
  if (rec?.model) send("lab", { event });
}
function reviewControls() {
  $("modeName").textContent = $("mode").selectedOptions[0].textContent;
  $("privacy").textContent =
    $("mode").value === "off"
      ? "Only " + providerName() + " receives the prompt"
      : "Prompt + drafts to Jev via OpenCode Go";
  $("lock").hidden = !value().trim();
  $("lock").querySelector("span").textContent = locks.length
    ? "Locks (" + locks.length + ")"
    : "Lock";
  const visible = current && !current.plain && current.hash;
  $("inspect").hidden = $("summary").hidden = !visible;
  $("inspect").disabled = $("summary").disabled = busy();
  if (!visible) return;
  const r = current.report,
    o = current.result;
  const n = r?.findings.filter(
    (_, i) => !current.dismissed?.includes(i),
  ).length;
  const headline = busy()
    ? running.phase || "Reviewing…"
    : !r
      ? "Review stopped"
      : r.error || o.warnings.length
        ? "Review incomplete"
        : n
          ? n + " to check"
          : current.mode === "off"
            ? "Local checks"
            : r.omitted || o.profile.omitted
              ? "Partial review"
              : r.findings.length
                ? "Flags dismissed"
                : "No flags";
  $("inspect").textContent = busy()
    ? "Working…"
    : n
      ? "Review (" + n + ")"
      : "Review";
  const mark = $("summary").querySelector("i");
  const clean =
    !busy() &&
    r &&
    !r.error &&
    !o.warnings.length &&
    !r.findings.length &&
    !r.omitted &&
    !o.profile.omitted &&
    current.mode !== "off";
  mark.dataset.icon = clean
    ? "check"
    : busy()
      ? "refresh"
      : n || r?.error
        ? "alert"
        : "search";
  mark.querySelector("path").setAttribute("d", icons[mark.dataset.icon]);
  $("summary").classList.toggle("flag", !busy() && !!(n || r?.error));
  $("reviewText").textContent =
    (o?.candidates.length > 1 && !o.change
      ? o.candidates.length + " drafts · "
      : "") + headline;
}
$("mode").onchange = () => {
  reviewControls();

  send("intensity", { mode: $("mode").value });
};
$("privacy").onclick = () => {
  sheet("Intelligence");
  para(
    providerName() +
      " receives the prompt when you rewrite. With Jev enabled, OpenCode Go also receives submitted text, drafts and explanation excerpts for TypeSafe Jev 1.14. Common sensitive patterns are masked for review. Leave private data out.",
  );
  for (const [name, text] of [
    [$("mode").options[0].textContent, "One rewrite and local checks. No Jev."],
    ["Fast", "One rewrite and up to 30 targeted questions."],
    ["Thorough", "One rewrite and up to 100 questions."],
    ["Deep", "Up to two drafts with blind comparisons."],
    ["Maximum", "Up to three drafts and 556 questions including comparisons."],
  ])
    row(name, text);
  para(
    "Automatic improvements send aggregate counts and synthetic tests to OpenCode Go, even in Model only. Cloud usage may incur charges. You choose when to preview a repair. An edit can trigger a fresh review of both versions. Changing this setting affects the next request.",
  );
  action("Done", closeSheet, true);
};
function toggleLock(text) {
  if (locks.includes(text)) locks = locks.filter((l) => l !== text);
  else if (locks.length < 32) {
    locks = [...locks, text];
    record("locked", current || { model, think: override });
  }
  reviewControls();
}
function showLocks() {
  sheet("Locked text");
  para(
    "Select a phrase in your original prompt, then click Lock to preserve the exact wording on the next rewrite or recheck. Up to 32 passages.",
  );
  for (const l of locks) {
    const a = add(content, "article", "");
    quote(a, "", l);
    button(a, "Unlock", () => {
      toggleLock(l);
      showLocks();
    });
  }
  action("Done", closeSheet, true);
}
$("lock").onclick = () => {
  const text = value().slice(source.selectionStart, source.selectionEnd).trim();
  if (text && !locks.includes(text)) {
    toggleLock(text);
    source.setSelectionRange(source.selectionEnd, source.selectionEnd);
  }
  showLocks();
};
function edit(op, span, text) {
  if (op === "replace" && (!model || loadingReasoning)) {
    notice("Choose a model and wait for it to load first.");
    return;
  }
  if (busy() || !current?.hash || current.source !== value()) return;
  const { prompt, notes, plain, hash } = current;
  const req = {
    id: ++sequence,
    source: value(),
    mode: $("mode").value,
    model,
    locks: [...locks],
    edit: { draft: { prompt, notes, plain }, hash, op, span, text },
  };
  if (override != null) req.think = override;
  running = {
    ...req,
    level: override ?? options.default,
    phase: "Checking the draft…",
  };
  closeSheet();
  controls();
  send("rewrite", req);
}
function finishReview(o) {
  const { edit: e, phase, ...req } = running;
  running = null;
  const old = current;
  if (e && old?.hash !== e.hash) {
    controls();
    return;
  }
  const rec = { ...req, result: o, idx: 0, ...o.candidates[0] };
  if (e?.op === "recheck") {
    rec.model = old.model;
    rec.level = old.level;
    rec.think = old.think;
    rec.parent = old;
    rec.rechecked = true;
  }
  if (!o.change) {
    remember(rec);
    render(rec);
    if (e) openReview();
    return;
  }
  controls();
  const next = { ...req, result: o, idx: 1, ...o.candidates[1], parent: old };
  if (e.op !== "replace") {
    next.model = old.model;
    next.think = old.think;
    next.level = old.level;
  }
  sheet("Preview edit");
  pair(content, "Before", "After", ...o.change);
  title("Rechecked prompt");
  quote(content, "", next.prompt);
  const r = next.report;
  add(content, "small", usageText(o.usage, o.writes));
  if (o.blocked) para(o.blocked, content, "warn");
  if (r.error) para(r.error, content, "warn");
  if (r.omitted || o.profile.omitted) para("Some review checks were skipped.");
  for (const f of r.findings) row(f.kind, f.reason);
  action("Keep previous", () => {
    record("rejected");
    closeSheet();
  });
  if (!o.blocked)
    action(
      "Apply edit",
      () => {
        if (
          current !== old ||
          current.hash !== e.hash ||
          value() !== req.source
        )
          return;
        if (e.op === "manual") {
          record("edited", next);
          const delta = next.prompt.length - old.prompt.length;
          if (delta) record(delta > 0 ? "expanded" : "shortened", next);
          if (next.prompt.split("\n").length !== old.prompt.split("\n").length)
            record("restructured", next);
        } else record("kept", next);
        remember(next);
        render(next);
        closeSheet();
      },
      true,
    );
}
function manual() {
  sheet("Edit rewritten prompt");
  para(
    "Preview your changes with the selected intelligence level before applying them.",
  );
  const t = add(content, "textarea", "");
  t.value = current.prompt;
  t.spellcheck = false;
  t.dir = "auto";
  t.setAttribute("aria-label", "Edited prompt");
  action("Cancel", closeSheet);
  const ok = action(
    "Check edit",
    () => edit("manual", undefined, t.value),
    true,
  );
  t.oninput = () =>
    (ok.disabled = !t.value.trim() || t.value === current.prompt);
  t.oninput();
  t.focus();
}
function openReview(tab = "Findings") {
  if (busy() || !current) return;
  const { result: o, report: r, mode } = current;
  sheet("Review");
  if (o) {
    const tabs = ["Findings", "Requirements", "Loop checks"];
    if (o.candidates.length > 1 && !o.change) tabs.push("Drafts");
    for (const t of tabs)
      button(
        $("tabs"),
        t,
        () => openReview(t),
        t === tab ? "chosen" : "subtle",
      );
    $("tabs").querySelector(".chosen")?.setAttribute("aria-current", "page");
    $("sheet").dataset.tab = tab;
    const p = o.profile;
    if (tab === "Findings") {
      for (const warning of new Set([...o.warnings, r.error].filter(Boolean)))
        para(warning, content, "warn");
      if (p.clarify) quote(content, "Possible clarification", p.clarify);
      if (p.single)
        para(
          "Automatic alternatives and suggested edits are paused for this prompt.",
        );
      if (
        mode !== $("mode").value ||
        JSON.stringify(locks) !== JSON.stringify(current.locks)
      )
        para(
          "Settings or locks changed since this review. Recheck to use the new selection.",
          content,
          "warn",
        );
      if (mode === "off")
        para("Local checks only. Enable Jev and recheck for semantic review.");
      if (!r.findings.length)
        para("No issues flagged by the completed checks.");
      const groups = new Map();
      r.findings.forEach((f, i) => {
        const key = JSON.stringify([
          f.source?.start,
          f.target?.start,
          f.target && f.source ? "" : f.reason,
        ]);
        if (!groups.has(key)) groups.set(key, { f, ids: [] });
        groups.get(key).ids.push(i);
      });
      for (const { f, ids } of groups.values()) {
        const a = add(content, "article", "");
        const dismissed = current.dismissed?.includes(ids[0]);
        add(
          a,
          "strong",
          [...new Set(ids.map((i) => r.findings[i].kind))].join(" · ") +
            (dismissed ? " · Dismissed" : ""),
        );
        add(
          a,
          "small",
          f.hard
            ? "Local check"
            : "Jev judgment · " +
                f.probability.toFixed(2) +
                " model probability",
        );
        if (!dismissed) {
          for (const reason of new Set(ids.map((i) => r.findings[i].reason)))
            para(reason, a);
          if (f.source && f.target)
            pair(a, "Original", "Rewrite", f.source.text, f.target.text);
          else if (f.target || f.source)
            quote(
              a,
              f.source ? "Original" : "Rewrite",
              (f.source || f.target).text,
            );
          if (f.source)
            button(
              a,
              locks.includes(f.source.text) ? "Unlock" : "Lock original",
              () => {
                toggleLock(f.source.text);
                openReview();
              },
            );
          if (
            f.target &&
            !f.target.protected &&
            !p.single &&
            !p.omitted &&
            !p.clarify &&
            !r.error &&
            !r.omitted &&
            p.task &&
            $("mode").value !== "off" &&
            !locks.some((l) => f.target.text.includes(l))
          ) {
            if (ids.some((i) => r.findings[i].removable))
              button(a, "Preview removal", () => edit("remove", f.target));
            button(a, "Ask " + providerName() + " to fix", () =>
              edit("replace", f.target),
            );
          }
        }
        button(
          a,
          dismissed ? "Restore" : "Dismiss",
          () => {
            current.dismissed = dismissed
              ? current.dismissed.filter((i) => !ids.includes(i))
              : [...(current.dismissed || []), ...ids];
            if (!dismissed) record("dismissed");
            reviewControls();
            openReview();
          },
          "link",
        );
      }
    } else if (tab === "Requirements") {
      para(
        "Locks take effect on your next request. Uncertain and unchecked passages still count as source material.",
      );
      o.requirements.forEach((s, i) => {
        const a = add(content, "article", "");
        row(p.roles[i] || "Unchecked", r.coverage[i], a);
        quote(a, s.protected ? "Protected passage" : "", s.text);
        button(a, locks.includes(s.text) ? "Unlock" : "Lock exact text", () => {
          toggleLock(s.text);
          openReview(tab);
        });
      });
    } else if (tab === "Loop checks") {
      title(p.task || "Local checks");
      para(p.hint || "Task strategy unavailable.");
      if (p.tags.length) para(p.tags.join(" · "));
      if (r.scores.length)
        para(
          "Jev rates each check from absent (0) to specific and sufficient (2).",
        );
      for (const [label, s] of r.scores) {
        const line = row(label, s.toFixed(2) + " / 2");
        const meter = document.createElement("meter");
        meter.max = 2;
        meter.value = s;
        meter.setAttribute("aria-label", label);
        line.insertBefore(meter, line.lastChild);
      }
    } else {
      para(
        o.recommended == null
          ? "No clear winner. Choose any draft to inspect."
          : "Recommended after checks · " + o.candidates[o.recommended].name,
      );
      for (const v of o.votes) {
        title(
          o.candidates[v.first].name + " vs " + o.candidates[v.second].name,
        );
        for (const [label, outcome] of v.dimensions)
          row(
            label,
            outcome === "First"
              ? o.candidates[v.first].name
              : outcome === "Second"
                ? o.candidates[v.second].name
                : outcome,
          );
      }
      o.candidates.forEach((d, i) => {
        const a = add(content, "article", "");
        row(d.name, d.eligible ? "Eligible" : "Excluded from ranking", a);
        quote(
          a,
          d.report.error ||
            d.report.findings.length +
              (d.report.findings.length === 1 ? " flag" : " flags"),
          d.prompt,
        );
        if (current.idx === i) add(a, "small", "Current draft");
        else
          button(a, "Use this draft", () => {
            record("selected");
            const next = {
              ...current,
              ...d,
              idx: i,
              dismissed: [],
              parent: current,
            };
            remember(next);
            render(next);
            closeSheet();
          });
      });
    }
    const usage = add(content, "div", "", "usage");
    if (mode !== "off") {
      add(
        usage,
        "small",
        r.pairs +
          " of " +
          r.possible +
          " passage pairs checked · " +
          (p.omitted + r.omitted) +
          " questions skipped by budget",
      );
    }
    add(usage, "small", usageText(o.usage, o.writes));
  } else para("The rewrite is intact. Recheck to finish the review.");
  if (current.parent)
    action(current.rechecked ? "Previous review" : "Undo", () => {
      record("reverted");
      render(current.parent);
      closeSheet();
    });
  action("Edit manually", manual);
  action("Recheck", () => edit("recheck"), true);
}
$("inspect").onclick = $("summary").onclick = () => openReview();
function openLab(tab = "Applied") {
  sheet("Improvements");
  $("sheet").dataset.tab = tab;
  const history = (labState.history || []).slice().reverse();
  const changes = history.filter((entry) => entry.applied);
  for (const label of ["Applied", "All checks", "How it works"]) {
    const b = button(
      $("tabs"),
      label,
      () => openLab(label),
      tab === label ? "chosen" : "subtle",
    );
    if (tab === label) b.setAttribute("aria-current", "page");
  }
  if (labError) {
    para(labError, content, "warn");
    if (!labState.history && tab !== "How it works") return;
  }
  if (tab === "How it works") {
    title("Automatic checks");
    para(
      "The first completed rewrite starts a check. Later checks need five more rewrites and at least one hour since the last start. Rewrites stay available while checks run.",
    );
    title("What changes");
    para(
      "DeepSeek tests a new writing rule on fresh examples and a 32-stage agent plan. It compares rewrites in both orders and runs the plan as a text exercise. The app checks the exact result. A rule must improve at least one test and pass every other test. It then applies to future rewrites across all models.",
    );
    title("What leaves this Mac");
    para(
      "OpenCode Go receives aggregate counts, recent rules and test results, and synthetic examples. Your prompts, drafts and edits stay out of these checks. Your chosen rewrite provider receives the active rule with your prompt.",
    );
    title("Recent activity");
    const signals = labState.recent || {};
    row("Rewrites", String(signals.rewrites || 0));
    for (const [key, count] of Object.entries(signals.actions || {}))
      row(key[0].toUpperCase() + key.slice(1), String(count));
  } else {
    const entries = tab === "Applied" ? changes : history;
    const intro = add(content, "div", "", "labIntro");
    title(
      labState.in_flight
        ? labProgress || "Testing a new rule…"
        : changes.length
          ? "Automatic improvements are on"
          : "Learning from your rewrites",
      intro,
    );
    if (labState.in_flight) {
      const heading = intro.querySelector("h3");
      heading.id = "labProgress";
      heading.setAttribute("role", "status");
    }
    para(
      labState.in_flight
        ? "Keep the app open until checks finish. You can continue rewriting."
        : "Rules that pass every check apply automatically across all models.",
      intro,
    );
    if (!entries.length && !labState.in_flight) {
      title(tab === "Applied" ? "No changes yet" : "No completed checks yet");
      para(
        history.length
          ? "See All checks for the test results."
          : "The first completed rewrite starts a background check. Each change will appear here with its reason.",
      );
    }
    const previousRules = new Map();
    let prior = "Built-in rewrite guidance only.";
    for (const entry of labState.history || []) {
      previousRules.set(entry, prior);
      if (entry.applied) prior = entry.rule;
    }
    for (const entry of entries) {
      const article = add(content, "article", "", "improvement");
      const status = entry.applied
        ? entry === changes[0]
          ? "Active"
          : "Applied"
        : entry.tests.length
          ? "Unchanged"
          : "Check interrupted";
      const date = new Date(entry.at * 1000).toLocaleString(undefined, {
        dateStyle: "medium",
        timeStyle: "short",
      });
      add(
        article,
        "small",
        status + " · " + date,
        entry.applied ? "applied" : "",
      );
      if (entry.rule) add(article, "strong", entry.rule);
      para(entry.why, article);
      if (!entry.tests.length) continue;
      const details = add(article, "details", "");
      details.dataset.at = entry.at;
      const wins = entry.tests.filter(
        (test) => test.verdict === "Better",
      ).length;
      add(
        details,
        "summary",
        wins + " of " + entry.tests.length + " tests improved · View evidence",
      );
      if (!entry.applied) {
        const failed = entry.tests.find(
          (t) => t.verdict !== "Better" && t.verdict !== "Tie",
        );
        const reason = failed
          ? failed.name + " · " + failed.verdict
          : "No test improved.";
        details.before(node("p", "Kept the previous rule. " + reason, "warn"));
      }
      quote(details, "Previous guidance", previousRules.get(entry));
      if (entry.signals)
        add(
          details,
          "small",
          entry.signals.rewrites +
            (entry.signals.rewrites === 1 ? " rewrite · " : " rewrites · ") +
            entry.signals.blocking +
            (entry.signals.blocking === 1
              ? " blocking flag · "
              : " blocking flags · ") +
            entry.signals.locks +
            (entry.signals.locks === 1
              ? " locked passage"
              : " locked passages"),
        );
      for (const test of entry.tests) {
        row(test.name, test.verdict, details);
        para(test.evidence, details);
      }
    }
  }
  add(actions, "small", "OpenCode Go · DeepSeek V4.1 Flash · High");
  add(actions, "small", "Up to 17 calls per check. Charges may apply.");
}
$("lab").onclick = () => openLab();
controls();
refresh();
