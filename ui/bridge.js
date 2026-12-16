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
const sample = [
  { path: "C:\\Akten\\Bescheid_2024.pdf", name: "Bescheid_2024.pdf", size: 412_000, pages: 3 },
  { path: "C:\\Akten\\Scan_Arztbrief.pdf", name: "Scan_Arztbrief.pdf", size: 3_800_000, pages: 5 },
  { path: "C:\\Akten\\Vertrag_Mustermann.pdf", name: "Vertrag_Mustermann.pdf", size: 96_000, pages: 12 },
];
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

const mock = {
  default_output_dir: async () => "C:\\Users\\Sie\\Schwest-Export",
  pick_pdfs: async () => sample,
  pick_folder_pdfs: async () => sample,
  inspect_paths: async () => sample,
  pick_output_dir: async () => "C:\\Users\\Sie\\Dokumente\\Geschwärzt",
  open_path: async () => {},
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
        await wait(350);
      }
      if (i === 2) emit({ kind: "error", path: file, message: "Die PDF ist passwortgeschützt und wurde übersprungen." });
      else emit({ kind: "ok", path: file, output: file.replace(".pdf", "_geschwaerzt.pdf"), areas: 4 + i, unmatched: i, blank_pages: 0 });
    }
    emit({ kind: "done" });
  },
};
