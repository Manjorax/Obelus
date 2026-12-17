import { call, onJob, onDrop, native } from "./bridge.js";
import { openReview } from "./review.js";

const $ = (id) => document.getElementById(id);
const files = new Map(); // Pfad -> { name, size, pages, state, detail, output }
let running = false;

const els = {
  drop: $("drop"), list: $("files"), section: $("list-section"), count: $("count"),
  bar: $("bar"), status: $("status"), progress: $("progress"), start: $("start"),
  saveAll: $("save-all"), cancel: $("cancel"), notice: $("notice"), dialog: $("settings"),
};

// ---- Einstellungen (nur im Speicher; der Schlüssel wird nie abgelegt) ----
const stored = JSON.parse(localStorage.getItem("schwest.settings") || "{}");
const settings = { terms: "", searchable: false, pseudonymize: false, reviewFirst: true, autoUpdate: true, outDir: "", ...stored };
const persist = () => {
  const { ...safe } = settings;
  localStorage.setItem("schwest.settings", JSON.stringify(safe));
};

function syncForm() {
  $("out-dir").value = settings.outDir;
  $("terms").value = settings.terms;
  $("searchable").checked = settings.searchable;
  $("pseudonymize").checked = settings.pseudonymize;
  $("review-first").checked = settings.reviewFirst;
  $("auto-update").checked = settings.autoUpdate;
}
function readForm() {
  settings.outDir = $("out-dir").value.trim();
  settings.terms = $("terms").value;
  settings.searchable = $("searchable").checked;
  settings.pseudonymize = $("pseudonymize").checked;
  settings.reviewFirst = $("review-first").checked;
  settings.autoUpdate = $("auto-update").checked;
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
  const values = [...files.values()];
  const pending = values.filter((f) => f.state !== "done" && f.state !== "review").length;
  const verb = settings.pseudonymize ? "pseudonymisieren" : "schwärzen";
  els.start.disabled = running || pending === 0;
  els.start.textContent = pending === 0 ? "Alles bearbeitet" : pending > 1 ? `${pending} PDFs ${verb}` : `PDF ${verb}`;
  const toSave = values.filter((f) => f.state === "review").length;
  els.saveAll.hidden = running || toSave === 0;
  els.saveAll.textContent = toSave > 1 ? `Alle ${toSave} speichern` : "Speichern";
  els.start.hidden = running || toSave > 0;
  $("pick-files").disabled = $("pick-folder").disabled = $("clear").disabled = running;
}

const LABEL = { ready: "Bereit", wait: "Wartet", work: "Wird bearbeitet", review: "Zu prüfen", done: "Fertig", error: "Fehler" };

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
  if (f.state === "done") actions.append(button("Öffnen", "primary", () => call("open_path", { path: f.output }), `${f.name} geöffnet im Standardprogramm`));
  if (f.state === "review" && !running) {
    actions.append(button("Prüfen", "primary", () => review(path), `${f.name} prüfen`));
    actions.append(button("Speichern", "ghost", () => saveNow(path), `${f.name} ohne Prüfung speichern`));
  }
  if (!running && f.state !== "done" && f.state !== "review") actions.append(button("Entfernen", "ghost", () => { files.delete(path); render(); }, `${f.name} entfernen`));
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

/** Fragt vor dem ersten Modell-Download nach der Zustimmung zu den Gemma-Bedingungen. */
async function termsAccepted() {
  const status = await call("model_status");
  if (!status.needs_terms) return true;
  const dialog = $("terms");
  const answer = await new Promise((resolve) => {
    dialog.addEventListener("close", () => resolve(dialog.returnValue), { once: true });
    dialog.returnValue = "no";
    dialog.showModal();
  });
  if (answer !== "yes") return false;
  await call("accept_model_terms");
  return true;
}

async function start() {
  readForm();
  if (!(await termsAccepted())) { say("Ohne Zustimmung zu den Gemma-Bedingungen kann Schwest das Sprachmodell nicht laden."); return; }
  const todo = [...files].filter(([, f]) => f.state !== "done" && f.state !== "review").map(([p]) => p);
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
      mode: settings.pseudonymize ? "pseudonymize" : "redact", review: settings.reviewFirst,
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
    els.notice.textContent = "Bitte prüfen Sie jede geschwärzte Datei, bevor Sie sie weitergeben. Die automatische Erkennung kann Stellen übersehen, besonders bei Handschrift, kleiner Schrift und schlechten Scans. Gelb markierte Stellen in der Prüfansicht sind unsicher gelesen oder Handschrift.";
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
    case "writing":
      Object.assign(f, { state: "work", progress: (e.page - 1) / e.total, detail: `Seite ${e.page} von ${e.total} wird geschrieben` });
      break;
    case "analyzed":
      reviewCount++;
      Object.assign(f, { state: "review", progress: 1, detail: summaryText(e, "gefunden. Bitte prüfen.") });
      els.progress.value = doneCount + errorCount + reviewCount;
      break;
    case "ok": {
      doneCount++;
      Object.assign(f, { state: "done", output: e.output, progress: 1, detail: summaryText(e, settings.pseudonymize ? "ersetzt" : "geschwärzt") });
      els.progress.value = doneCount + errorCount + reviewCount;
      break;
    }
    case "error":
      errorCount++;
      Object.assign(f, { state: "error", detail: e.message });
      els.progress.value = doneCount + errorCount + reviewCount;
      break;
    case "done":
      finish(reviewCount
        ? `${reviewCount} ${reviewCount === 1 ? "Datei wartet" : "Dateien warten"} auf Ihre Prüfung.${errorCount ? " Fehler bei " + errorCount + "." : ""}`
        : `${doneCount} von ${doneCount + errorCount} Dateien bearbeitet.${errorCount ? " Mit Fehlern bei " + errorCount + "." : ""}`, doneCount > 0);
      break;
    case "update_progress":
      for (const t of [$("update-result"), els.notice]) if (t.textContent.startsWith("Neue Version wird geladen")) t.textContent = `Neue Version wird geladen … ${e.percent} %`;
      break;
    case "cancelled": finish("Abgebrochen. Fertige Dateien bleiben erhalten."); break;
    case "blocked": finish(`Einrichtung fehlgeschlagen: ${e.message}`); break;
  }
  render();
});
let errorCount = 0;
let reviewCount = 0;
const resetCounters = () => { doneCount = 0; errorCount = 0; reviewCount = 0; };

function summaryText(e, tail) {
  const rest = [e.unmatched && `${e.unmatched} Fundstellen ohne Position`, e.blank_pages && `${e.blank_pages} Seiten ohne erkannten Text`, e.attention && `${e.attention} unsicher gelesene Stellen (Handschrift?)`].filter(Boolean);
  return `${e.areas} Stellen ${tail}${rest.length ? " · " + rest.join(", ") : ""}`;
}

// ---- Bedienung ----
const guard = (fn) => async (...a) => { try { await fn(...a); } catch (error) { say(String(error)); } };
$("open-log").addEventListener("click", guard(async () => call("open_log")));
$("pick-files").addEventListener("click", guard(async () => add(await call("pick_pdfs"))));
$("pick-folder").addEventListener("click", guard(async () => add(await call("pick_folder_pdfs"))));
$("clear").addEventListener("click", () => { files.clear(); els.notice.hidden = true; say("Bereit."); render(); });
els.start.addEventListener("click", () => { resetCounters(); start(); });
els.cancel.addEventListener("click", () => { call("cancel_job"); els.cancel.disabled = true; say("Wird nach dem aktuellen Schritt beendet …"); });
/** „Was ist neu“: Release-Notes als einfache Liste (nur Text, kein HTML aus der Quelle). */
function renderNotes(target, notes) {
  if (!notes?.length) return;
  const details = document.createElement("details");
  details.className = "whatsnew";
  const summary = document.createElement("summary");
  summary.textContent = "Was ist neu";
  details.append(summary);
  for (const { version, body } of notes) {
    const h = document.createElement("h3");
    h.textContent = `Version ${version}`;
    details.append(h);
    let list = null;
    for (const raw of body.split("\n")) {
      const line = raw.trim();
      if (!line) { list = null; continue; }
      if (line.startsWith("- ")) {
        if (!list) details.append((list = document.createElement("ul")));
        list.append(Object.assign(document.createElement("li"), { textContent: line.slice(2) }));
      } else {
        list = null;
        const p = document.createElement("p");
        if (line.startsWith("#")) p.className = "kind";
        p.textContent = line.replace(/^#+\s*/, "");
        details.append(p);
      }
    }
  }
  target.append(details);
}

/** Fragt nach einer neueren Version. Bei „stumm“ erscheint nur ein Hinweis, wenn es eine gibt. */
async function checkUpdate(silent) {
  const out = $("update-result");
  if (!silent) out.textContent = "Wird geprüft …";
  try {
    const u = await call("check_update");
    if (u.newer) {
      out.textContent = `Version ${u.latest} ist verfügbar (installiert: ${u.current}). `;
      const actions = (target) => {
        if (u.installer && u.checksum) target.append(button("Jetzt aktualisieren", "primary", () => installUpdate(u, target), "Neue Version laden, prüfen und installieren"));
        target.append(button("Download-Seite öffnen", "link", () => call("open_release_page", { url: u.page })));
      };
      actions(out);
      renderNotes($("update-notes"), u.notes);
      if (silent) {
        els.notice.hidden = false;
        els.notice.textContent = `Neue Version ${u.latest} verfügbar (installiert: ${u.current}). `;
        actions(els.notice);
        renderNotes(els.notice, u.notes);
      }
    } else if (!silent) {
      out.textContent = `Schwest ist aktuell (Version ${u.current}).`;
    }
  } catch (error) {
    if (!silent) out.textContent = String(error);
  }
}
/** Lädt die neue Version, prüft die Prüfsumme, startet den Installer und beendet Schwest. */
async function installUpdate(u, target) {
  target.textContent = "Neue Version wird geladen … 0 %";
  try {
    await call("install_update", { installer: u.installer, checksum: u.checksum });
    target.textContent = "Der Installer startet. Schwest beendet sich jetzt.";
  } catch (error) {
    target.textContent = `${String(error)} `;
    target.append(button("Download-Seite öffnen", "link", () => call("open_release_page", { url: u.page })));
  }
}

$("check-update").addEventListener("click", () => checkUpdate(false));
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

// ---- Prüfen und Speichern ----
async function exportMarks(path, marks) {
  const f = files.get(path);
  Object.assign(f, { state: "work", detail: "Wird geschrieben …", progress: 0.5 });
  render();
  try {
    const out = await call("export_file", { request: { path, out_dir: settings.outDir, marks, searchable: settings.searchable,
      mode: settings.pseudonymize ? "pseudonymize" : "redact" } });
    Object.assign(f, { state: "done", output: out.output, progress: 1, detail: `${out.areas} Stellen ${settings.pseudonymize ? "ersetzt" : "geschwärzt"}` });
    say(`${f.name} gespeichert.`);
    els.notice.hidden = false;
    els.notice.textContent = "Bitte prüfen Sie die gespeicherte Datei, bevor Sie sie weitergeben.";
  } catch (error) {
    Object.assign(f, { state: "review", detail: `Speichern fehlgeschlagen: ${error}` });
    throw error;
  } finally { render(); }
}

async function review(path) {
  const f = files.get(path);
  try {
    await openReview({ path, name: f.name, pseudonymize: settings.pseudonymize, onSave: (marks) => exportMarks(path, marks), onClose: () => { render(); document.querySelector(`[data-path="${CSS.escape(path)}"] button`)?.focus(); } });
  } catch (error) { say(String(error)); }
}

async function saveNow(path) {
  try { await exportMarks(path, (await call("get_review", { path })).marks); } catch (error) { say(String(error)); }
}

els.saveAll.addEventListener("click", async () => {
  for (const [path, f] of [...files]) if (f.state === "review") await saveNow(path);
});
if (settings.autoUpdate) setTimeout(() => checkUpdate(true), 1500);
