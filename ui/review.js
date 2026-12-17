// Prüfansicht: Stellen ansehen, entfernen, ergänzen. Erst danach wird die PDF geschrieben.
import { call } from "./bridge.js";
import { t } from "./i18n.js";

const $ = (id) => document.getElementById(id);
const kindName = (k) => t(`kind.${k}`);
const markName = (m) => m.text || (m.kind === "unterschrift" ? t("mark.signature") : m.kind === "handschrift" ? t("mark.hand") : t("mark.area"));
const attName = (k) => t(`att.${k}`);

let state = null;

const el = (tag, props = {}, ...kids) => { const n = Object.assign(document.createElement(tag), props); n.append(...kids); return n; };
const pct = (v, total) => `${(v / total) * 100}%`;
const activeCount = () => state.marks.filter((m) => m.on).length;

const saveLabel = () => t(state.pseudonymize ? "review.save.pseudo" : "review.save.redact");

/** Nach einem Sprachwechsel bei offener Prüfansicht neu beschriften. */
export function refreshReview() {
  if (!state) return;
  $("review-title").textContent = t("review.title", { name: state.name });
  if (!state.saving) $("review-save").textContent = saveLabel();
  $("page-label").textContent = t("page.label", { page: state.page + 1, total: state.data.pages.length });
  $("sheet-img").alt = t("sheet.page.alt", { page: state.page + 1, total: state.data.pages.length, name: state.name });
  drawOverlay();
  renderList();
}

export function isOpen() { return state !== null; }

/** Öffnet die Prüfansicht. `onSave(marks)` bekommt die Stellen, die ausgegeben werden sollen. */
export async function openReview({ path, name, pseudonymize, onSave, onClose }) {
  const data = await call("get_review", { path });
  state = { path, name, pseudonymize, onSave, onClose, data, page: 0, nextId: 100000, saving: false,
    marks: data.marks.map((m) => ({ ...m, on: true })), draft: null };
  $("review-title").textContent = t("review.title", { name });
  $("review-save").textContent = saveLabel();
  document.body.classList.add("reviewing");
  $("review").hidden = false;
  $("review-title").tabIndex = -1;
  $("review-title").focus();
  await showPage(0);
  renderList();
}

export function closeReview() {
  if (!state) return;
  const { onClose } = state;
  state = null;
  $("review").hidden = true;
  document.body.classList.remove("reviewing");
  onClose?.();
}

async function showPage(index) {
  const { data } = state;
  state.page = Math.max(0, Math.min(data.pages.length - 1, index));
  $("page-label").textContent = t("page.label", { page: state.page + 1, total: data.pages.length });
  $("page-prev").disabled = state.page === 0;
  $("page-next").disabled = state.page === data.pages.length - 1;
  const img = $("sheet-img");
  img.alt = t("sheet.page.alt", { page: state.page + 1, total: data.pages.length, name: state.name });
  const wanted = state.page;
  const src = await call("preview_page", { path: state.path, page: wanted, width: 1400 });
  if (!state || state.page !== wanted) return;
  img.src = src;
  drawOverlay();
}

function drawOverlay() {
  const { data, page } = state;
  const { width, height } = data.pages[page];
  const box = (item, className) => {
    const b = el("button", { type: "button", className });
    Object.assign(b.style, { left: pct(item.left, width), top: pct(item.top, height),
      width: pct(item.right - item.left, width), height: pct(item.bottom - item.top, height) });
    return b;
  };
  const nodes = [];
  for (const w of data.words.filter((x) => x.page === page)) {
    const b = box(w, "word");
    b.tabIndex = -1;
    b.title = t("word.add", { text: w.text });
    b.setAttribute("aria-hidden", "true");
    b.dataset.word = JSON.stringify({ left: w.left, top: w.top, right: w.right, bottom: w.bottom, text: w.text });
    nodes.push(b);
  }
  for (const a of (data.attention || []).filter((x) => x.page === page)) {
    const b = box(a, `att ${a.kind}`);
    b.setAttribute("aria-label", t("att.click", { label: attName(a.kind) }));
    b.append(el("span", { className: "tag", textContent: attName(a.kind) }));
    b.addEventListener("click", () => addManual({ left: a.left, top: a.top, right: a.right, bottom: a.bottom }));
    nodes.push(b);
  }
  for (const m of state.marks.filter((x) => x.page === page)) {
    const b = box(m, `mk${m.on ? "" : " off"}`);
    b.dataset.id = m.id;
    b.setAttribute("aria-pressed", String(m.on));
    b.setAttribute("aria-label", t("mark.aria", { name: markName(m), kind: kindName(m.kind), state: t(m.on ? (state.pseudonymize ? "mark.on.pseudo" : "mark.on.redact") : "mark.off") }));
    b.append(el("span", { className: "tag", textContent: `${kindName(m.kind)}${m.on ? "" : t("mark.tag.off")}` }));
    b.addEventListener("click", () => toggle(m.id));
    if (m.manual) {
      // Eigene Bereiche lassen sich auch ganz entfernen.
      const del = el("span", { className: "del", textContent: "×", title: t("mark.del"), role: "button" });
      del.addEventListener("click", (e) => { e.stopPropagation(); removeMark(m.id); });
      b.append(del);
    }
    nodes.push(b);
  }
  $("overlay").replaceChildren(...nodes);
}

function removeMark(id) {
  state.marks = state.marks.filter((x) => x.id !== id);
  drawOverlay();
  renderList();
}

function toggle(id, on) {
  const m = state.marks.find((x) => x.id === id);
  if (!m) return;
  m.on = on ?? !m.on;
  drawOverlay();
  renderList();
}

function renderList() {
  const sorted = [...state.marks].sort((a, b) => a.page - b.page || a.top - b.top || a.left - b.left);
  const verb = t(state.pseudonymize ? "tail.pseudo" : "tail.redact");
  const hand = sorted.filter((m) => m.kind === "handschrift").length;
  const unclear = [hand && t("sum.hand", { n: hand }),
    state.data.unmatched && t("sum.model", { n: state.data.unmatched }),
    state.data.blank_pages && t("sum.blank", { n: state.data.blank_pages })].filter(Boolean);
  $("review-summary").textContent = `${t("sum.review", { on: activeCount(), total: sorted.length, n: sorted.length, verb })}${unclear.length ? " " + unclear.join(", ") + "." : ""}`;
  $("review-save").disabled = state.saving;
  const items = sorted.map((m) => {
    const id = `mk-${m.id}`;
    const box = el("input", { type: "checkbox", id, checked: m.on });
    box.addEventListener("change", () => toggle(m.id, box.checked));
    const li = el("li", { className: m.on ? "" : "off" }, box,
      el("label", { htmlFor: id, textContent: markName(m) }),
      el("span", { className: "meta", textContent: t("mark.meta", { kind: kindName(m.kind), page: m.page + 1 }) }));
    if (m.manual) {
      const del = el("button", { type: "button", className: "remove", textContent: t("btn.remove"), title: t("mark.del.row") });
      del.addEventListener("click", (e) => { e.stopPropagation(); removeMark(m.id); });
      li.append(del);
    }
    li.addEventListener("click", (e) => { if (e.target === li && state.page !== m.page) showPage(m.page); });
    return li;
  });
  $("mark-list").replaceChildren(...(items.length ? items
    : [el("li", { className: "none", textContent: t("list.none") })]));
}

function addManual(rect, text = "") {
  const id = state.nextId++;
  state.marks.push({ id, page: state.page, ...rect, text, kind: "manuell", key: `manuell-${id}`, manual: true, on: true });
  drawOverlay();
  renderList();
}

// Rechteck aufziehen oder Wort anklicken
function setupPointer() {
  const sheet = $("overlay");
  let start = null;
  sheet.addEventListener("pointerdown", (e) => {
    if (!state || e.target.classList.contains("mk") || e.target.closest(".mk")) return;
    const r = sheet.getBoundingClientRect();
    start = { x: e.clientX, y: e.clientY, r, word: e.target.dataset?.word };
    sheet.setPointerCapture(e.pointerId);
  });
  sheet.addEventListener("pointermove", (e) => {
    if (!start) return;
    const { r } = start;
    const [x0, x1] = [start.x, e.clientX].sort((a, b) => a - b);
    const [y0, y1] = [start.y, e.clientY].sort((a, b) => a - b);
    let d = sheet.querySelector(".draft");
    if (!d) { d = el("div", { className: "draft" }); sheet.append(d); }
    Object.assign(d.style, { left: `${x0 - r.left}px`, top: `${y0 - r.top}px`, width: `${x1 - x0}px`, height: `${y1 - y0}px` });
  });
  sheet.addEventListener("pointerup", (e) => {
    if (!start || !state) return;
    const s = start;
    start = null;
    sheet.querySelector(".draft")?.remove();
    const { width, height } = state.data.pages[state.page];
    const res = { r: s.r, word: s.word, moved: Math.hypot(e.clientX - s.x, e.clientY - s.y), width, height };
    if (res.moved > 8) {
      const [x0, x1] = [s.x, e.clientX].sort((a, b) => a - b);
      const [y0, y1] = [s.y, e.clientY].sort((a, b) => a - b);
      const k = res.width / res.r.width;
      addManual({ left: (x0 - res.r.left) * k, top: (y0 - res.r.top) * k, right: (x1 - res.r.left) * k, bottom: (y1 - res.r.top) * k });
    } else if (res.word) {
      const w = JSON.parse(res.word);
      addManual({ left: w.left, top: w.top, right: w.right, bottom: w.bottom }, w.text);
    }
  });
  sheet.addEventListener("pointercancel", () => { start = null; sheet.querySelector(".draft")?.remove(); });
}
setupPointer();

$("page-prev").addEventListener("click", () => showPage(state.page - 1));
$("page-next").addEventListener("click", () => showPage(state.page + 1));
$("review-back").addEventListener("click", closeReview);
document.addEventListener("keydown", (e) => { if (e.key === "Escape" && state && !$("settings").open) closeReview(); });

$("search-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  const term = $("search-term").value.trim();
  if (!term || !state) return;
  const found = await call("search_marks", { path: state.path, term, first_id: state.nextId });
  state.nextId += found.length + 1;
  state.marks.push(...found.map((m) => ({ ...m, on: true })));
  drawOverlay();
  renderList();
  $("review-summary").textContent = found.length ? t("term.added", { n: found.length, term }) + $("review-summary").textContent : t("term.none", { term });
  if (found.length) $("search-term").value = "";
});

$("review-save").addEventListener("click", async () => {
  if (!state || state.saving) return;
  state.saving = true;
  $("review-save").disabled = true;
  $("review-save").textContent = t("review.saving");
  const marks = state.marks.filter((m) => m.on).map(({ on, ...m }) => m);
  try { await state.onSave(marks); closeReview(); }
  catch (error) { if (state) { state.saving = false; $("review-save").disabled = false; $("review-summary").textContent = t("save.failed", { error }); } }
});
