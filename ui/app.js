import { call, onJob, onDrop, native } from "./bridge.js";
import { openReview, refreshReview } from "./review.js";
import { t, resolve, setLanguage, lang } from "./i18n.js";

const $ = (id) => document.getElementById(id);
const files = new Map(); // Pfad -> { name, size, pages, state, detail, output }
let running = false;
const noticeText = () => t(noticeKey) + (settings.keepName ? " " + t("notice.name") : "");
let noticeKey = null; // Schlüssel des angezeigten Hinweises, damit er bei Sprachwechsel neu geschrieben wird

const els = {
  drop: $("drop"), list: $("files"), section: $("list-section"), count: $("count"),
  bar: $("bar"), status: $("status"), progress: $("progress"), start: $("start"),
  saveAll: $("save-all"), cancel: $("cancel"), notice: $("notice"), dialog: $("settings"),
};

// ---- Einstellungen (nur im Speicher; der Schlüssel wird nie abgelegt) ----
// Einstellungen aus der Zeit vor der Umbenennung (früherer Schlüssel) werden weiter gelesen.
const stored = JSON.parse(localStorage.getItem("obelus.settings") || localStorage.getItem("schwest.settings") || "{}");
const settings = { language: "system", terms: "", searchable: false, pseudonymize: false, keepName: false, reviewFirst: true, autoUpdate: true, outDir: "", ...stored };
const persist = () => {
  const { ...safe } = settings;
  localStorage.setItem("obelus.settings", JSON.stringify(safe));
};

/** Wendet die gewählte Sprache an (Oberfläche und Meldungen aus dem Kern). */
async function applyLanguage() {
  setLanguage(resolve(settings.language));
  document.title = t("doc.title");
  try { await call("set_language", { code: lang() }); } catch { /* Meldungen bleiben dann in der alten Sprache */ }
}

/** Nach einem Sprachwechsel: alles neu beschriften, was nicht über data-i18n läuft. */
function refreshTexts() {
  if (noticeKey && !els.notice.hidden) els.notice.textContent = noticeText();
  render();
  refreshReview();
}

function syncForm() {
  $("language").value = settings.language;
  $("out-dir").value = settings.outDir;
  $("terms").value = settings.terms;
  $("searchable").checked = settings.searchable;
  $("pseudonymize").checked = settings.pseudonymize;
  $("keep-name").checked = settings.keepName;
  $("review-first").checked = settings.reviewFirst;
  $("auto-update").checked = settings.autoUpdate;
}
function readForm() {
  const before = settings.language;
  settings.language = $("language").value;
  settings.outDir = $("out-dir").value.trim();
  settings.terms = $("terms").value;
  settings.searchable = $("searchable").checked;
  settings.pseudonymize = $("pseudonymize").checked;
  settings.keepName = $("keep-name").checked;
  settings.reviewFirst = $("review-first").checked;
  settings.autoUpdate = $("auto-update").checked;
  persist();
  if (settings.language !== before) applyLanguage().then(refreshTexts);
}

// ---- Dateiliste ----
const fmtSize = (bytes) => bytes >= 1e6 ? `${(bytes / 1e6).toFixed(1).replace(".", lang() === "de" ? "," : ".")} MB` : `${Math.max(1, Math.round(bytes / 1e3))} KB`;
const pages = (n) => (n === 1 ? t("pages.one") : t("pages.many", { n }));
const fileDetail = (f) => `${pages(f.pages)} · ${fmtSize(f.size)}`;

function add(items) {
  let added = 0;
  for (const item of items) {
    if (!files.has(item.path)) { files.set(item.path, { ...item, state: "ready", detail: { key: "file" } }); added++; }
  }
  render();
  if (!added && items.length === 0) say(t("none.found"));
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
    els.start.disabled = running || pending === 0;
  const mode = settings.pseudonymize ? "pseudo" : "redact";
  els.start.textContent = pending === 0 ? t("start.done") : pending > 1 ? t(`start.many.${mode}`, { n: pending }) : t(`start.one.${mode}`);
  const toSave = values.filter((f) => f.state === "review").length;
  els.saveAll.hidden = running || toSave === 0;
  els.saveAll.textContent = toSave > 1 ? t("save.all", { n: toSave }) : t("save");
  els.start.hidden = running || toSave > 0;
  $("pick-files").disabled = $("pick-folder").disabled = $("clear").disabled = running;
}


/** Zeilentext einer Datei: feste Angaben werden bei Sprachwechsel neu gebildet. */
function detailText(f) {
  const d = f.detail;
  if (d === null || d === undefined) return "";
  if (typeof d === "string") return d;
  if (d.key === "file") return fileDetail(f);
  if (d.key === "summary") return summaryString(d.params);
  if (d.key === "saved") return t("saved.detail", { n: d.params.n, tail: t(d.params.tail) });
  if (d.key === "text") return d.params.text;
  return t(d.key, d.params);
}

/** Warnhinweise einer Datei (aus der Analyse), in der Sprache der Oberfläche. */
function warningTexts(list) {
  return (list || []).map((w) => {
    if (w.code === "model_not_involved") return t("warn.model", { n: w.failed, failed: w.failed, total: w.total });
    if (w.code === "pages_without_text") return t("warn.pages", { n: w.pages });
    if (w.code === "uncertain_spots") return t("warn.uncertain", { n: w.count });
    return null;
  }).filter(Boolean);
}

function row(path, f) {
  const li = document.createElement("li");
  li.className = "file";
  li.dataset.state = f.state;
  li.dataset.path = path;
  const name = Object.assign(document.createElement("span"), { className: "name", textContent: f.name, title: path });
  const detail = Object.assign(document.createElement("span"), { className: "detail" + (f.state === "error" ? " err" : ""), textContent: detailText(f) });
  const state = Object.assign(document.createElement("span"), { className: "state", textContent: t(`state.${f.state}`) });
  const actions = document.createElement("span");
  actions.className = "actions";
  if (f.state === "done") actions.append(button(t("btn.open"), "primary", () => call("open_path", { path: f.output }), t("btn.open.aria", { name: f.name })));
  if (f.state === "review" && !running) {
    actions.append(button(t("btn.review"), "primary", () => review(path), t("btn.review.aria", { name: f.name })));
    actions.append(button(t("btn.savenow"), "ghost", () => saveNow(path), t("btn.savenow.aria", { name: f.name })));
  }
  if (!running && f.state !== "done" && f.state !== "review") actions.append(button(t("btn.remove"), "ghost", () => { files.delete(path); render(); }, t("btn.remove.aria", { name: f.name })));
  const meter = document.createElement("span");
  meter.className = "meter";
  meter.setAttribute("aria-hidden", "true");
  const fill = document.createElement("i");
  fill.style.width = `${(f.progress ?? 0) * 100}%`;
  meter.append(fill);
  const notes = warningTexts(f.warnings);
  if (notes.length) {
    const warn = Object.assign(document.createElement("span"), { className: "warn", textContent: `${t("warn.prefix")} ${notes.join(" · ")}` });
    li.append(name, state, actions, detail, warn, meter);
  } else li.append(name, state, actions, detail, meter);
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
  const dialog = $("terms-dialog");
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
  if (!(await termsAccepted())) { say(t("no.terms")); return; }
  const todo = [...files].filter(([, f]) => f.state !== "done" && f.state !== "review").map(([p]) => p);
  if (!todo.length) { say(t("all.done")); return; }
  for (const p of todo) Object.assign(files.get(p), { state: "wait", detail: { key: "wait.detail" }, progress: 0 });
  els.progress.max = todo.length; els.progress.value = 0;
  els.notice.hidden = true; noticeKey = null;
  setRunning(true);
  say(t("preparing"));
  const terms = settings.terms.split(",").map((t) => t.trim()).filter(Boolean);
  try {
    await call("start_job", { job: {
      files: todo, out_dir: settings.outDir, terms, searchable: settings.searchable, keep_name: settings.keepName,
      mode: settings.pseudonymize ? "pseudonymize" : "redact", review: settings.reviewFirst,
    } });
  } catch (error) {
    finish(t("failed", { error }));
  }
}

let doneCount = 0;
function finish(text, ok = false) {
  for (const f of files.values()) if (f.state === "wait" || f.state === "work") Object.assign(f, { state: "ready", detail: { key: "not.processed" }, progress: 0 });
  setRunning(false);
  say(text);
  if (ok) {
    els.notice.hidden = false;
    noticeKey = "notice.check";
    els.notice.textContent = noticeText();
  }
}

onJob((e) => {
  const f = e.path ? files.get(e.path) : null;
  switch (e.kind) {
    case "status": say(e.text); break;
    case "page":
      Object.assign(f, { state: "work", progress: (e.page - 1) / e.total, detail: { key: "page.checking", params: { page: e.page, total: e.total } } });
      say(t("page.status", { name: f.name, page: e.page, total: e.total }));
      break;
    case "writing":
      Object.assign(f, { state: "work", progress: (e.page - 1) / e.total, detail: { key: "page.writing", params: { page: e.page, total: e.total } } });
      break;
    case "analyzed":
      reviewCount++;
      Object.assign(f, { state: "review", progress: 1, warnings: e.warnings || [], detail: summaryText(e, "found.review") });
      els.progress.value = doneCount + errorCount + reviewCount;
      break;
    case "ok": {
      doneCount++;
      Object.assign(f, { state: "done", output: e.output, progress: 1, warnings: e.warnings || [], detail: summaryText(e, settings.pseudonymize ? "tail.pseudo" : "tail.redact") });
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
        ? (reviewCount === 1 ? t("waiting.one") : t("waiting.many", { n: reviewCount })) + (errorCount ? t("errors.at", { n: errorCount }) : "")
        : t("processed", { done: doneCount, total: doneCount + errorCount, n: doneCount + errorCount }) + (errorCount ? t("processed.errors", { n: errorCount }) : ""), doneCount > 0);
      break;
    case "update_progress":
      for (const n of [$("update-result"), els.notice]) if (n.dataset.loading) n.textContent = `${t("update.loading")} ${e.percent} %`;
      break;
    case "cancelled": finish(t("cancelled")); break;
    case "blocked": finish(t("setup.failed", { message: e.message })); break;
  }
  render();
});
let errorCount = 0;
let reviewCount = 0;
const resetCounters = () => { doneCount = 0; errorCount = 0; reviewCount = 0; };

/** Beschreibt eine Zusammenfassung so, dass sie bei Sprachwechsel neu formuliert werden kann. */
function summaryText(e, tail) {
  return { key: "summary", params: { areas: e.areas, tail, unmatched: e.unmatched, blank: e.blank_pages, attention: e.attention } };
}
function summaryString({ areas, tail, unmatched, blank, attention }) {
  const rest = [unmatched && t("sum.unmatched", { n: unmatched }), blank && t("sum.blank", { n: blank }), attention && t("sum.attention", { n: attention })].filter(Boolean);
  return `${t("sum.areas", { n: areas, tail: t(tail) })}${rest.length ? " · " + rest.join(", ") : ""}`;
}

// ---- Bedienung ----
const guard = (fn) => async (...a) => { try { await fn(...a); } catch (error) { say(String(error)); } };
$("open-log").addEventListener("click", guard(async () => call("open_log")));
$("pick-files").addEventListener("click", guard(async () => add(await call("pick_pdfs"))));
$("pick-folder").addEventListener("click", guard(async () => add(await call("pick_folder_pdfs"))));
$("clear").addEventListener("click", () => { files.clear(); els.notice.hidden = true; say(t("status.ready")); render(); });
els.start.addEventListener("click", () => { resetCounters(); start(); });
els.cancel.addEventListener("click", () => { call("cancel_job"); els.cancel.disabled = true; say(t("cancelling")); });
/** „Was ist neu“: Release-Notes als einfache Liste (nur Text, kein HTML aus der Quelle). */
function renderNotes(target, notes) {
  if (!notes?.length) return;
  const details = document.createElement("details");
  details.className = "whatsnew";
  const summary = document.createElement("summary");
  summary.textContent = t("whatsnew");
  details.append(summary);
  for (const { version, body } of notes) {
    const h = document.createElement("h3");
    h.textContent = t("version", { v: version });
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
  if (!silent) out.textContent = t("update.checking");
  try {
    const u = await call("check_update");
    if (u.newer) {
      out.textContent = t("update.available", u);
      const actions = (target) => {
        if (u.installer && u.checksum) target.append(button(t("update.now"), "primary", () => installUpdate(u, target), t("update.now.aria")));
        target.append(button(t("update.page"), "link", () => call("open_release_page", { url: u.page })));
      };
      actions(out);
      renderNotes($("update-notes"), u.notes);
      if (silent) {
        els.notice.hidden = false;
        els.notice.textContent = t("update.available.notice", u);
        actions(els.notice);
        renderNotes(els.notice, u.notes);
      }
    } else if (!silent) {
      out.textContent = t("update.current", u);
    }
  } catch (error) {
    if (!silent) out.textContent = String(error);
  }
}
/** Lädt die neue Version, prüft die Prüfsumme, startet den Installer und beendet Obelus. */
async function installUpdate(u, target) {
  target.dataset.loading = "1";
  target.textContent = `${t("update.loading")} 0 %`;
  try {
    await call("install_update", { installer: u.installer, checksum: u.checksum });
    delete target.dataset.loading;
    target.textContent = t("update.starting");
  } catch (error) {
    delete target.dataset.loading;
    target.textContent = `${String(error)} `;
    target.append(button(t("update.page"), "link", () => call("open_release_page", { url: u.page })));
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

await applyLanguage();
if (!settings.outDir) settings.outDir = await call("default_output_dir");
syncForm();
render();

// ---- Prüfen und Speichern ----
async function exportMarks(path, marks) {
  const f = files.get(path);
  Object.assign(f, { state: "work", detail: { key: "writing" }, progress: 0.5 });
  render();
  try {
    const out = await call("export_file", { request: { path, out_dir: settings.outDir, marks, searchable: settings.searchable, keep_name: settings.keepName,
      mode: settings.pseudonymize ? "pseudonymize" : "redact" } });
    Object.assign(f, { state: "done", output: out.output, progress: 1, detail: { key: "saved", params: { n: out.areas, tail: settings.pseudonymize ? "tail.pseudo" : "tail.redact" } } });
    say(t("saved.status", { name: f.name }));
    els.notice.hidden = false;
    noticeKey = "saved.notice";
    els.notice.textContent = noticeText();
  } catch (error) {
    Object.assign(f, { state: "review", detail: { key: "save.failed", params: { error } } });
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
