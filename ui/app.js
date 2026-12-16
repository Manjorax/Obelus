import { call, onJob, onDrop, native } from "./bridge.js";

const $ = (id) => document.getElementById(id);
const files = new Map(); // Pfad -> { name, size, pages, state, detail, output }
let running = false;

const els = {
  drop: $("drop"), list: $("files"), section: $("list-section"), count: $("count"),
  bar: $("bar"), status: $("status"), progress: $("progress"), start: $("start"),
  cancel: $("cancel"), notice: $("notice"), dialog: $("settings"),
};

// ---- Einstellungen (nur im Speicher; der Schlüssel wird nie abgelegt) ----
const stored = JSON.parse(localStorage.getItem("schwest.settings") || "{}");
const settings = { terms: "", searchable: false, outDir: "", ...stored };
const persist = () => {
  const { ...safe } = settings;
  localStorage.setItem("schwest.settings", JSON.stringify(safe));
};

function syncForm() {
  $("out-dir").value = settings.outDir;
  $("terms").value = settings.terms;
  $("searchable").checked = settings.searchable;
}
function readForm() {
  settings.outDir = $("out-dir").value.trim();
  settings.terms = $("terms").value;
  settings.searchable = $("searchable").checked;
  persist();
}

// ---- Dateiliste ----
const fmtSize = (bytes) => bytes >= 1e6 ? `${(bytes / 1e6).toFixed(1).replace(".", ",")} MB` : `${Math.max(1, Math.round(bytes / 1e3))} KB`;
const pages = (n) => (n === 1 ? "1 Seite" : `${n} Seiten`);

function add(items) {
  let added = 0;
  for (const item of items) {
    if (!files.has(item.path)) { files.set(item.path, { ...item, state: "ready", detail: `${pages(item.pages)} · ${fmtSize(item.size)}` }); added++; }
  }
  render();
  if (!added && items.length === 0) say("Keine PDF-Dateien gefunden.");
}

function render() {
  const has = files.size > 0;
  document.body.classList.toggle("has-files", has);
  els.section.hidden = !has;
  els.bar.hidden = !has;
  els.count.textContent = has ? `(${files.size})` : "";
  els.list.replaceChildren(...[...files].map(([path, f]) => row(path, f)));
  const pending = [...files.values()].filter((f) => f.state !== "done").length;
  els.start.disabled = running || pending === 0;
  els.start.textContent = pending === 0 ? "Alles geschwärzt" : pending > 1 ? `${pending} PDFs schwärzen` : "PDF schwärzen";
  $("pick-files").disabled = $("pick-folder").disabled = $("clear").disabled = running;
}

const LABEL = { ready: "Bereit", wait: "Wartet", work: "Wird bearbeitet", done: "Fertig", error: "Fehler" };

function row(path, f) {
  const li = document.createElement("li");
  li.className = "file";
  li.dataset.state = f.state;
  li.dataset.path = path;
  const name = Object.assign(document.createElement("span"), { className: "name", textContent: f.name, title: path });
  const detail = Object.assign(document.createElement("span"), { className: "detail" + (f.state === "error" ? " err" : ""), textContent: f.detail });
  const state = Object.assign(document.createElement("span"), { className: "state", textContent: LABEL[f.state] });
  const actions = document.createElement("span");
  actions.className = "actions";
  if (f.state === "done") actions.append(button("Öffnen", "primary", () => call("open_path", { path: f.output }), `${f.name} geschwärzt öffnen`));
  if (!running && f.state !== "done") actions.append(button("Entfernen", "ghost", () => { files.delete(path); render(); }, `${f.name} entfernen`));
  const meter = document.createElement("span");
  meter.className = "meter";
  meter.setAttribute("aria-hidden", "true");
  const fill = document.createElement("i");
  fill.style.width = `${(f.progress ?? 0) * 100}%`;
  meter.append(fill);
  li.append(name, state, actions, detail, meter);
  return li;
}
function button(text, kind, onClick, label) {
  const b = Object.assign(document.createElement("button"), { type: "button", className: kind, textContent: text });
  if (label) b.setAttribute("aria-label", label);
  b.addEventListener("click", onClick);
  return b;
}
const say = (text) => { els.status.textContent = text; };

// ---- Auftrag ----
function setRunning(value) {
  running = value;
  els.cancel.hidden = !value;
  els.progress.hidden = !value;
  els.start.hidden = value;
  render();
}

async function start() {
  readForm();
  const todo = [...files].filter(([, f]) => f.state !== "done").map(([p]) => p);
  if (!todo.length) { say("Alle Dateien sind schon geschwärzt."); return; }
  for (const p of todo) Object.assign(files.get(p), { state: "wait", detail: "Wartet auf die Bearbeitung", progress: 0 });
  els.progress.max = todo.length; els.progress.value = 0;
  els.notice.hidden = true;
  setRunning(true);
  say("Wird vorbereitet. Beim ersten Mal kann das einige Minuten dauern.");
  const terms = settings.terms.split(",").map((t) => t.trim()).filter(Boolean);
  try {
    await call("start_job", { job: {
      files: todo, out_dir: settings.outDir, terms, searchable: settings.searchable,
    } });
  } catch (error) {
    finish(`Das hat nicht geklappt: ${error}`);
  }
}

let doneCount = 0;
function finish(text, ok = false) {
  for (const f of files.values()) if (f.state === "wait" || f.state === "work") Object.assign(f, { state: "ready", detail: "Nicht bearbeitet", progress: 0 });
  setRunning(false);
  say(text);
  if (ok) {
    els.notice.hidden = false;
    els.notice.textContent = "Bitte prüfen Sie jede geschwärzte Datei, bevor Sie sie weitergeben. Die automatische Erkennung kann Stellen übersehen, besonders bei Handschrift, kleiner Schrift und schlechten Scans.";
  }
}

onJob((e) => {
  const f = e.path ? files.get(e.path) : null;
  switch (e.kind) {
    case "status": say(e.text); break;
    case "page":
      Object.assign(f, { state: "work", progress: (e.page - 1) / e.total, detail: `Seite ${e.page} von ${e.total} wird geprüft` });
      say(`${f.name}: Seite ${e.page} von ${e.total}`);
      break;
    case "ok": {
      doneCount++;
      const rest = [e.unmatched && `${e.unmatched} Fundstellen ohne Position`, e.blank_pages && `${e.blank_pages} Seiten ohne erkannten Text`].filter(Boolean);
      Object.assign(f, { state: "done", output: e.output, progress: 1,
        detail: `${e.areas} Stellen geschwärzt${rest.length ? " · " + rest.join(", ") : ""}` });
      els.progress.value = doneCount + errorCount;
      break;
    }
    case "error":
      errorCount++;
      Object.assign(f, { state: "error", detail: e.message });
      els.progress.value = doneCount + errorCount;
      break;
    case "done": finish(`${doneCount} von ${doneCount + errorCount} Dateien geschwärzt.${errorCount ? " Mit Fehlern bei " + errorCount + "." : ""}`, doneCount > 0); break;
    case "cancelled": finish("Abgebrochen. Fertige Dateien bleiben erhalten."); break;
    case "blocked": finish(`Einrichtung fehlgeschlagen: ${e.message}`); break;
  }
  render();
});
let errorCount = 0;
const resetCounters = () => { doneCount = 0; errorCount = 0; };

// ---- Bedienung ----
const guard = (fn) => async (...a) => { try { await fn(...a); } catch (error) { say(String(error)); } };
$("pick-files").addEventListener("click", guard(async () => add(await call("pick_pdfs"))));
$("pick-folder").addEventListener("click", guard(async () => add(await call("pick_folder_pdfs"))));
$("clear").addEventListener("click", () => { files.clear(); els.notice.hidden = true; say("Bereit."); render(); });
els.start.addEventListener("click", () => { resetCounters(); start(); });
els.cancel.addEventListener("click", () => { call("cancel_job"); els.cancel.disabled = true; say("Wird nach dem aktuellen Schritt beendet …"); });
$("open-settings").addEventListener("click", () => { syncForm(); els.dialog.showModal(); });
$("settings-form").addEventListener("submit", readForm);
$("pick-out").addEventListener("click", guard(async () => { const dir = await call("pick_output_dir"); if (dir) $("out-dir").value = dir; }));

// Ziehen und Ablegen
let depth = 0;
const over = () => els.drop.classList.add("over");
const leave = () => { depth = 0; els.drop.classList.remove("over"); };
onDrop({ over, leave, drop: guard(async (paths) => { leave(); if (!running) add(await call("inspect_paths", { paths })); }) });
if (!native) { // Im Browser: Ablegen nimmt die Attrappen-Dateien
  window.addEventListener("dragover", (e) => { e.preventDefault(); over(); });
  window.addEventListener("dragleave", () => leave());
  window.addEventListener("drop", guard(async (e) => { e.preventDefault(); leave(); add(await call("inspect_paths", { paths: [] })); }));
}
window.addEventListener("beforeunload", (e) => { if (running) e.preventDefault(); });

if (!settings.outDir) settings.outDir = await call("default_output_dir");
syncForm();
render();
