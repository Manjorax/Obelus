// Verbindung zwischen Oberfläche und Rust-Kern.
// In der App läuft alles über Tauri-Befehle. Im Browser (Entwurf, Tests) simuliert eine Attrappe den Ablauf.
const tauri = window.__TAURI__;

export const native = Boolean(tauri);

export async function call(command, args = {}) {
  if (tauri) return tauri.core.invoke(command, args);
  return mock[command](args);
}

/** Ereignisse des laufenden Auftrags. Gibt eine Funktion zum Abmelden zurück. */
export async function onJob(handler) {
  if (tauri) return tauri.event.listen("job", (event) => handler(event.payload));
  mockHandlers.add(handler);
  return () => mockHandlers.delete(handler);
}

/** Dateien, die aufs Fenster gezogen werden (nur in der App mit echten Pfaden). */
export async function onDrop({ over, leave, drop }) {
  if (!tauri) return;
  await tauri.webview.getCurrentWebview().onDragDropEvent((event) => {
    const { type, paths } = event.payload;
    if (type === "over" || type === "enter") over();
    else if (type === "drop") drop(paths);
    else leave();
  });
}

// ---- Attrappe für den Browser ----
const mockHandlers = new Set();
const emit = (payload) => mockHandlers.forEach((h) => h(payload));
let cancelled = false;
let mockTerms = false;
const sample = [
  { path: "C:\\Akten\\Bescheid_2024.pdf", name: "Bescheid_2024.pdf", size: 412_000, pages: 3 },
  { path: "C:\\Akten\\Scan_Arztbrief.pdf", name: "Scan_Arztbrief.pdf", size: 3_800_000, pages: 5 },
  { path: "C:\\Akten\\Vertrag_Mustermann.pdf", name: "Vertrag_Mustermann.pdf", size: 96_000, pages: 12 },
];
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

const mock = {
  set_language: async () => {},
  default_output_dir: async () => "C:\\Users\\Sie\\Schwest-Export",
  pick_pdfs: async () => sample,
  pick_folder_pdfs: async () => sample,
  inspect_paths: async () => sample,
  pick_output_dir: async () => "C:\\Users\\Sie\\Dokumente\\Geschwärzt",
  open_path: async () => {},
  open_log: async () => {},
  check_update: async () => ({ current: "0.1.0", latest: "0.2.0", newer: true, page: "https://github.com/Manjorax/Schwest/releases/latest", notes: [{ version: "0.2.0", body: "### Added\n- Beispiel für „Was ist neu“." }], installer: "https://github.com/Manjorax/Schwest/releases/download/v0.2.0/Schwest-Setup.exe", checksum: "https://github.com/Manjorax/Schwest/releases/download/v0.2.0/Schwest-Setup.exe.sha256" }),
  install_update: async () => { throw new Error("Im Vorschaumodus gibt es kein Update."); },
  open_release_page: async () => {},
  model_status: async () => ({ present: false, needs_terms: !mockTerms, terms_url: "https://ai.google.dev/gemma/terms" }),
  accept_model_terms: async () => { mockTerms = true; },
  cancel_job: async () => { cancelled = true; },
  async start_job({ job }) {
    cancelled = false;
    emit({ kind: "status", text: "Erkennung wird gestartet …" });
    await wait(600);
    for (const [i, file] of job.files.entries()) {
      const item = sample.find((s) => s.path === file) ?? { pages: 3 };
      for (let page = 1; page <= item.pages; page++) {
        if (cancelled) return emit({ kind: "cancelled" });
        emit({ kind: "page", path: file, page, total: item.pages });
        await wait(300);
      }
      if (i === 2) { emit({ kind: "error", path: file, message: "The PDF is password-protected and was skipped." }); continue; }
      const marks = demo.marks.length + i;
      emit(job.review
        ? { kind: "analyzed", path: file, areas: marks, unmatched: i, blank_pages: 0 }
        : { kind: "ok", path: file, output: file.replace(".pdf", "_geschwaerzt.pdf"), areas: marks, unmatched: i, blank_pages: 0 });
    }
    emit({ kind: "done" });
  },
  get_review: async () => structuredClone(demo),
  preview_page: async ({ page }) => pageSvg(page),
  search_marks: async ({ term, first_id }) => demo.words.filter((w) => w.text.toLowerCase().includes(term.toLowerCase()) && !demo.marks.some((m) => m.left === w.left && m.top === w.top))
    .map((w, i) => ({ id: first_id + i, page: w.page, left: w.left, top: w.top, right: w.right, bottom: w.bottom, text: w.text, kind: "begriff", key: w.text.toLowerCase(), manual: true })),
  export_file: async ({ request }) => { await wait(700); return { output: request.path.replace(".pdf", "_geschwaerzt.pdf"), areas: request.marks.length }; },
};

// Beispielseite: drei Zeilen mit Angaben, gleiche Koordinaten für Bild und Stellen.
const lines = [
  { y: 120, parts: [["Antragsteller:", 60], ["Maria", 150, "person"], ["Mustermann", 200, "person"]] },
  { y: 160, parts: [["Geboren", 60], ["am", 125], ["12.03.1984", 150, "datum"], ["in", 235], ["Leipzig", 255]] },
  { y: 200, parts: [["Kontakt:", 60], ["maria@beispiel.de", 125, "email"]] },
  { y: 260, parts: [["Der", 60], ["Antrag", 95], ["wurde", 150], ["fristgerecht", 200], ["eingereicht.", 275]] },
];
const demo = { pages: [{ width: 595, height: 842 }], marks: [], words: [], attention: [], unmatched: 0, blank_pages: 0 };
let id = 1;
for (const line of lines) for (const [text, x, kind] of line.parts) {
  const w = { page: 0, left: x, top: line.y - 14, right: x + text.length * 7.4, bottom: line.y + 5, text };
  demo.words.push(w);
  if (kind) demo.marks.push({ id: id++, ...w, kind, key: text.toLowerCase(), manual: false });
}
demo.pages = [0, 1, 2].map(() => ({ width: 595, height: 842 }));
const pageSvg = (page) => {
  const text = lines.flatMap((l) => l.parts.map(([t, x]) => `<text x="${x}" y="${l.y}" font-family="Segoe UI, sans-serif" font-size="13" fill="#222">${t}</text>`)).join("");
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="595" height="842" viewBox="0 0 595 842"><rect width="595" height="842" fill="#fff"/>${page === 0 ? text : ""}<text x="60" y="800" font-size="10" fill="#999" font-family="sans-serif">Seite ${page + 1}</text></svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
};
