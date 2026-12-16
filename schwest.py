"""Schwest desktop application."""
from contextlib import ExitStack, redirect_stderr, redirect_stdout
from pathlib import Path
import os
import queue
import subprocess
import sys
import threading
import traceback
import tkinter as tk
from tkinter import filedialog, messagebox, ttk

from bundled_gemma import local_gemma
from ollama_setup import prepare
from openai_backend import OpenAIEndpoint
from redaction import Cancelled, MODELS, Ollama, make_ocr, redact


BUILTIN = "Gemma 3 4B · integriert"
OLLAMA = "Ollama lokal"
CUSTOM = "Eigener OpenAI-Endpunkt"


class App:
    def __init__(self, root):
        self.root = root
        self.files = []
        self.events = queue.Queue()
        self.cancel = threading.Event()
        self.running = False
        self.refreshing_models = False
        self.finished = 0
        self.errors = 0
        self.endpoint_settings = ("http://127.0.0.1:1234/v1", "", "")
        root.title("Schwest · PDF-Schwärzung")
        root.geometry("860x735")
        root.minsize(720, 665)
        root.configure(background="#eef2f6")
        root.protocol("WM_DELETE_WINDOW", self.close)

        style = ttk.Style(root)
        style.theme_use("clam")
        style.configure("TFrame", background="#eef2f6")
        style.configure("TLabel", background="#eef2f6", foreground="#17263a", font=("Segoe UI", 10))
        style.configure("Title.TLabel", font=("Segoe UI", 25, "bold"))
        style.configure("Section.TLabel", font=("Segoe UI", 11, "bold"))
        style.configure("TButton", font=("Segoe UI", 10), padding=(10, 5))
        style.configure("Start.TButton", background="#173f77", foreground="#ffffff")
        style.map("Start.TButton", background=[("disabled", "#62748a"), ("active", "#225598")])
        style.configure("Treeview", rowheight=27, font=("Segoe UI", 10), background="#ffffff",
                        fieldbackground="#ffffff", foreground="#17263a")
        style.configure("Treeview.Heading", font=("Segoe UI", 10, "bold"))

        pane = ttk.Frame(root, padding=23)
        pane.pack(fill="both", expand=True)
        pane.columnconfigure(0, weight=1)
        pane.rowconfigure(3, weight=1)
        ttk.Label(pane, text="Schwest", style="Title.TLabel").grid(row=0, column=0, sticky="w")
        ttk.Label(pane, text="PDFs und Scans im Stapel schwärzen").grid(
            row=1, column=0, sticky="w", pady=(1, 16))

        actions = ttk.Frame(pane)
        actions.grid(row=2, column=0, sticky="ew", pady=(0, 7))
        self.buttons = []
        for label, command in (("PDFs hinzufügen", self.add_files), ("Ordner importieren", self.add_folder),
                               ("Auswahl entfernen", self.remove)):
            button = ttk.Button(actions, text=label, command=command)
            button.pack(side="left", padx=(0, 6))
            self.buttons.append(button)

        table = ttk.Frame(pane)
        table.grid(row=3, column=0, sticky="nsew")
        self.tree = ttk.Treeview(table, columns=("file", "status"), show="headings", selectmode="extended")
        self.tree.heading("file", text="PDF-Datei")
        self.tree.heading("status", text="Status")
        self.tree.column("file", width=265, minwidth=150)
        self.tree.column("status", width=520, minwidth=245)
        scroll = ttk.Scrollbar(table, orient="vertical", command=self.tree.yview)
        self.tree.configure(yscrollcommand=scroll.set)
        self.tree.pack(side="left", fill="both", expand=True)
        scroll.pack(side="right", fill="y")
        self.tree.bind("<Double-1>", self.open_selection)
        self.outputs = {}

        options = ttk.Frame(pane)
        options.grid(row=4, column=0, sticky="ew", pady=(15, 8))
        options.columnconfigure(1, weight=1)
        self.directory = tk.StringVar(value=str(Path.home() / "Schwest-Export"))
        self.model = tk.StringVar(value=MODELS[0])
        self.provider = tk.StringVar(value=BUILTIN)
        self.terms = tk.StringVar()
        self.searchable = tk.BooleanVar(value=False)
        ttk.Label(options, text="Ausgabeordner").grid(row=0, column=0, sticky="w", padx=(0, 12))
        target = ttk.Entry(options, textvariable=self.directory)
        target.grid(row=0, column=1, sticky="ew", padx=(0, 6))
        browse = ttk.Button(options, text="Auswählen", command=self.choose_directory)
        browse.grid(row=0, column=2, sticky="ew")
        ttk.Button(options, text="Öffnen", command=self.open_folder).grid(row=0, column=3, padx=(6, 0))

        ttk.Label(options, text="Modellanbieter").grid(row=1, column=0, sticky="w")
        self.providers = ttk.Combobox(options, textvariable=self.provider,
                                      values=(BUILTIN, OLLAMA, CUSTOM), state="readonly")
        self.providers.grid(row=1, column=1, sticky="ew", padx=(0, 6), pady=5)
        self.providers.bind("<<ComboboxSelected>>", self.provider_changed)
        self.setup_button = ttk.Button(options, text="Jetzt einrichten", command=self.setup)
        self.setup_button.grid(row=1, column=2, columnspan=2, sticky="ew")
        self.model_label = ttk.Label(options, text="Lokales Modell")
        self.model_label.grid(row=2, column=0, sticky="w")
        self.models = ttk.Combobox(options, textvariable=self.model, state="normal")
        self.models.grid(row=2, column=1, sticky="ew", padx=(0, 6))
        self.refresh_models_button = ttk.Button(options, text="Modelle aktualisieren",
                                               command=lambda: self.refresh_models(notify=True))
        self.refresh_models_button.grid(row=2, column=2, columnspan=2, sticky="ew")
        self.endpoint_note = ttk.Label(options)
        self.endpoint_note.grid(row=2, column=1, columnspan=3, sticky="w")
        self.endpoint_note.grid_remove()
        ttk.Label(options, text="Zusätzliche Begriffe").grid(row=3, column=0, sticky="w", pady=(5, 0))
        terms = ttk.Entry(options, textvariable=self.terms)
        terms.grid(row=3, column=1, columnspan=3, sticky="ew", pady=(5, 0))
        ttk.Label(options, text="Optional, durch Kommas getrennt").grid(row=4, column=1, sticky="w", pady=(3, 0))
        searchable = ttk.Checkbutton(options, text="Geschwärzte PDFs durchsuchbar machen",
                                     variable=self.searchable)
        searchable.grid(row=5, column=1, columnspan=3, sticky="w", pady=(5, 0))
        self.buttons += [target, browse, terms, self.setup_button, searchable]

        footer = ttk.Frame(pane)
        footer.grid(row=5, column=0, sticky="ew")
        self.start_button = ttk.Button(footer, text="Stapel schwärzen", style="Start.TButton", command=self.start)
        self.start_button.pack(side="left")
        self.stop_button = ttk.Button(footer, text="Abbrechen", command=self.stop, state="disabled")
        self.stop_button.pack(side="left", padx=7)
        self.status = tk.StringVar(value="Bitte alle Exporte vor der Weitergabe prüfen.")
        ttk.Label(footer, textvariable=self.status).pack(side="left", padx=5)
        self.progress = ttk.Progressbar(pane, mode="determinate", maximum=1)
        self.progress.grid(row=6, column=0, sticky="ew", pady=(10, 0))
        self.root.after(80, self.drain_events)
        self.provider_changed()

    def import_paths(self, paths):
        for path in paths:
            path = Path(path).resolve()
            if path not in self.files and path.is_file() and path.suffix.casefold() == ".pdf":
                self.files.append(path)
                self.tree.insert("", "end", iid=str(path), values=(path.name, "Bereit"))

    def add_files(self):
        self.import_paths(filedialog.askopenfilenames(filetypes=[("PDF-Dateien", "*.pdf")]))

    def add_folder(self):
        folder = filedialog.askdirectory()
        if folder:
            try:
                self.import_paths(sorted(Path(folder).iterdir()))
            except OSError as exc:
                messagebox.showerror("Ordner nicht lesbar", str(exc))

    def remove(self):
        for item in self.tree.selection():
            self.tree.delete(item)
            self.files.remove(Path(item))
            self.outputs.pop(item, None)

    def choose_directory(self):
        choice = filedialog.askdirectory()
        if choice:
            self.directory.set(choice)

    @staticmethod
    def open_path(path):
        try:
            if sys.platform == "win32":
                os.startfile(path)
            else:
                subprocess.Popen(["xdg-open", str(path)])
        except OSError as exc:
            messagebox.showerror("Öffnen fehlgeschlagen", str(exc))

    def open_selection(self, event):
        item = self.tree.identify_row(event.y)
        if item in self.outputs:
            self.open_path(self.outputs[item])

    def open_folder(self):
        path = Path(self.directory.get()).expanduser()
        if path.is_dir() and self.directory.get().strip():
            self.open_path(path)
        else:
            messagebox.showinfo("Ausgabeordner", "Der gewählte Ordner existiert noch nicht.")

    def provider_changed(self, event=None):
        provider = self.provider.get()
        if provider == OLLAMA:
            self.model_label.configure(text="Lokales Modell")
            self.endpoint_note.grid_remove()
            self.models.grid()
            self.refresh_models_button.grid()
            self.setup_button.grid()
            self.setup_button.configure(text="Jetzt einrichten", command=self.setup)
            self.refresh_models()
        else:
            self.models.grid_remove()
            self.refresh_models_button.grid_remove()
            self.endpoint_note.grid()
            if provider == CUSTOM:
                self.model_label.configure(text="Dokumenttext an")
                self.setup_button.grid()
                self.setup_button.configure(text="Endpunkt einrichten", command=self.configure_endpoint)
                self.refresh_endpoint_note()
            else:
                self.model_label.configure(text="Einrichtung")
                self.setup_button.grid_remove()
                self.endpoint_note.configure(text="Automatisch beim ersten Stapel · ca. 2,5 GB Modell-Download")

    def refresh_models(self, notify=False):
        if self.refreshing_models or self.running or self.provider.get() != OLLAMA:
            return
        self.refreshing_models = True
        self.refresh_models_button.configure(state="disabled")

        def read_models():
            try:
                models = Ollama.installed_models()
                self.events.put(("models", models, notify, None))
            except (RuntimeError, ValueError) as exc:
                self.events.put(("models", None, notify, str(exc)))

        threading.Thread(target=read_models, daemon=True).start()

    def refresh_endpoint_note(self):
        try:
            backend = OpenAIEndpoint(*self.endpoint_settings)
            self.endpoint_note.configure(text=backend.origin)
        except ValueError:
            self.endpoint_note.configure(text="Endpunkt und Modell angeben")

    def configure_endpoint(self):
        dialog = tk.Toplevel(self.root)
        dialog.title("OpenAI-kompatibler Endpunkt")
        dialog.transient(self.root)
        dialog.resizable(False, False)
        panel = ttk.Frame(dialog, padding=18)
        panel.pack(fill="both", expand=True)
        fields = tuple(tk.StringVar(master=dialog, value=value) for value in self.endpoint_settings)
        for row, (label, field) in enumerate(zip(("URL", "Modell", "API-Schlüssel (optional)"), fields)):
            ttk.Label(panel, text=label).grid(row=row, column=0, sticky="w", padx=(0, 12), pady=5)
            ttk.Entry(panel, textvariable=field, width=52, show="*" if row == 2 else "").grid(
                row=row, column=1, sticky="ew", pady=5)
        ttk.Label(panel, text="Erkannter Dokumenttext wird an diese Adresse gesendet. "
                              "Für entfernte Server HTTPS verwenden.",
                  wraplength=500).grid(row=3, column=0, columnspan=2, sticky="w", pady=(8, 8))

        def save():
            settings = tuple(field.get().strip() for field in fields)
            try:
                OpenAIEndpoint(*settings)
            except ValueError as exc:
                messagebox.showerror("Ungültiger Endpunkt", str(exc), parent=dialog)
                return
            self.endpoint_settings = settings
            self.refresh_endpoint_note()
            dialog.destroy()

        ttk.Button(panel, text="Übernehmen", command=save).grid(row=4, column=1, sticky="e")
        dialog.grab_set()
        dialog.wait_window()

    def validate_ollama_model(self):
        try:
            model = Ollama(self.model.get()).model
            self.model.set(model)
            return True
        except ValueError as exc:
            messagebox.showerror("Ungültiges Ollama-Modell", str(exc))
            return False

    def setup(self):
        if not self.validate_ollama_model():
            return
        self.cancel.clear()
        self.set_running(True)
        threading.Thread(target=self.process, args=((), None, self.model.get(), (), None, OLLAMA),
                         daemon=True).start()

    def start(self):
        if not self.files:
            messagebox.showinfo("Stapel leer", "Füge zuerst PDF-Dateien hinzu.")
            return
        if not self.directory.get().strip():
            messagebox.showinfo("Ausgabeordner fehlt", "Wähle einen Ausgabeordner.")
            return
        try:
            directory = Path(self.directory.get().strip()).expanduser().resolve()
            directory.mkdir(parents=True, exist_ok=True)
        except (OSError, RuntimeError) as exc:
            messagebox.showerror("Ausgabeordner", str(exc))
            return
        backend = None
        if self.provider.get() == OLLAMA:
            if not self.validate_ollama_model():
                return
        elif self.provider.get() == CUSTOM:
            try:
                backend = OpenAIEndpoint(*self.endpoint_settings)
            except ValueError:
                self.configure_endpoint()
                try:
                    backend = OpenAIEndpoint(*self.endpoint_settings)
                except ValueError:
                    return
        extra = tuple(term.strip() for term in self.terms.get().split(",") if term.strip())
        self.finished = self.errors = 0
        self.outputs.clear()
        for path in self.files:
            self.tree.set(str(path), "status", "Wartet")
        self.progress.configure(maximum=len(self.files), value=0)
        self.set_running(True)
        self.status.set("Lokales Modell und OCR werden vorbereitet …")
        self.cancel.clear()
        threading.Thread(target=self.process,
                         args=(tuple(self.files), directory, self.model.get(), extra, backend,
                               self.provider.get(), self.searchable.get()),
                         daemon=True).start()

    def process(self, files, directory, model, extra, backend, provider, searchable=False):
        def progress(detail):
            self.events.put(("status", detail))

        try:
            with ExitStack() as stack:
                if provider == BUILTIN:
                    llm = stack.enter_context(local_gemma(self.cancel.is_set, progress))
                elif provider == OLLAMA:
                    llm = prepare(model, self.cancel.is_set, progress)
                else:
                    llm = backend
                if not files:
                    self.events.put(("ready",))
                    return
                self.events.put(("status", "OCR wird vorbereitet …"))
                ocr = make_ocr()
                for path in files:
                    if self.cancel.is_set():
                        raise Cancelled()
                    try:
                        output, count, missed, unread = redact(
                            path, directory, llm.detect, ocr, extra, self.cancel.is_set,
                            lambda page, total: self.events.put(("page", str(path), page, total)),
                            searchable=searchable,
                            ocr_progress=lambda page, total: self.events.put(("ocr_page", str(path), page, total)),
                        )
                        self.events.put(("ok", str(path), output, count, missed, unread))
                    except Cancelled:
                        raise
                    except Exception as exc:
                        self.events.put(("error", str(path), str(exc)))
            self.events.put(("done",))
        except Cancelled:
            self.events.put(("cancelled",))
        except Exception as exc:
            self.events.put(("blocked", str(exc)))

    def drain_events(self):
        try:
            while True:
                kind, *data = self.events.get_nowait()
                if kind == "models":
                    models, notify, error = data
                    self.refreshing_models = False
                    if not self.running:
                        self.refresh_models_button.configure(state="normal")
                    if models is not None:
                        self.models.configure(values=models)
                    if notify and not self.running and self.provider.get() == OLLAMA:
                        if error:
                            messagebox.showinfo("Ollama-Modellliste", error)
                        elif not models:
                            self.status.set("Keine lokalen Ollama-Modelle installiert.")
                        else:
                            self.status.set(f"Lokale Ollama-Modelle verfügbar: {len(models)}")
                elif kind == "status":
                    if not self.cancel.is_set():
                        self.status.set(data[0])
                elif kind in ("page", "ocr_page"):
                    path, page, total = data
                    stage = "wird untersucht" if kind == "page" else "wird durchsuchbar gemacht"
                    self.tree.set(path, "status", f"Seite {page} / {total} {stage}")
                    self.tree.see(path)
                elif kind == "ok":
                    path, output, count, missed, unread = data
                    detail = f"{count} Flächen · Doppelklick zur Prüfung"
                    if missed or unread:
                        detail = f"{count} Flächen · {missed} unzugeordnet, {unread} Seiten ohne Text"
                    self.tree.set(path, "status", detail)
                    self.outputs[path] = output
                    self.update_count()
                elif kind == "error":
                    path, detail = data
                    self.errors += 1
                    self.tree.set(path, "status", f"Fehler · {detail}")
                    self.update_count()
                else:
                    self.set_running(False)
                    if kind == "ready":
                        self.status.set("Das lokale Modell ist bereit.")
                        self.refresh_models()
                    elif kind == "done":
                        self.status.set(f"{self.finished - self.errors} exportiert · {self.errors} Fehler")
                        self.refresh_models()
                    else:
                        label = "Abgebrochen" if kind == "cancelled" else "Ausstehend"
                        for item in self.tree.get_children():
                            if self.tree.set(item, "status") == "Wartet" or self.tree.set(item, "status").startswith("Seite "):
                                self.tree.set(item, "status", label)
                        self.status.set(label)
                        if kind == "blocked":
                            messagebox.showerror("Lokale Einrichtung fehlgeschlagen", data[0])
        except queue.Empty:
            self.root.after(80, self.drain_events)

    def update_count(self):
        self.finished += 1
        self.progress.configure(value=self.finished)

    def set_running(self, running):
        self.running = running
        for button in [*self.buttons, self.start_button]:
            button.configure(state="disabled" if running else "normal")
        self.models.configure(state="disabled" if running else "normal")
        self.refresh_models_button.configure(state="disabled" if running or self.refreshing_models else "normal")
        self.providers.configure(state="disabled" if running else "readonly")
        self.stop_button.configure(state="normal" if running else "disabled")

    def stop(self):
        self.cancel.set()
        self.stop_button.configure(state="disabled")
        self.status.set("Abbruch nach dem laufenden Schritt …")

    def close(self):
        if self.running:
            self.stop()
            return
        self.root.destroy()


if __name__ == "__main__":
    if "--self-test" in sys.argv or "--live-gemma" in sys.argv:
        from smoke_test import live_gemma, run

        test = live_gemma if "--live-gemma" in sys.argv else run
        log_path = os.environ.get("SCHWEST_TEST_LOG")
        code = 0
        with ExitStack() as stack:
            if log_path:
                log = stack.enter_context(open(log_path, "w", encoding="utf-8"))
                stack.enter_context(redirect_stdout(log))
                stack.enter_context(redirect_stderr(log))
            try:
                test()
            except Exception:
                traceback.print_exc()
                code = 1
        sys.exit(code)
    else:
        window = tk.Tk()
        App(window)
        window.mainloop()
