"""Schwest desktop application."""
from pathlib import Path
import os
import queue
import subprocess
import sys
import threading
import tkinter as tk
from tkinter import filedialog, messagebox, ttk

from ollama_setup import prepare
from redaction import Cancelled, MODELS, make_ocr, redact


class App:
    def __init__(self, root):
        self.root = root
        self.files = []
        self.events = queue.Queue()
        self.cancel = threading.Event()
        self.running = False
        self.finished = 0
        self.errors = 0
        root.title("Schwest · PDF-Schwärzung")
        root.geometry("860x690")
        root.minsize(720, 610)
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
        ttk.Label(pane, text="PDFs im Stapel schwärzen · Dokumente bleiben auf diesem PC").grid(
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
        self.terms = tk.StringVar()
        ttk.Label(options, text="Ausgabeordner").grid(row=0, column=0, sticky="w", padx=(0, 12))
        target = ttk.Entry(options, textvariable=self.directory)
        target.grid(row=0, column=1, sticky="ew", padx=(0, 6))
        browse = ttk.Button(options, text="Auswählen", command=self.choose_directory)
        browse.grid(row=0, column=2, sticky="ew")
        ttk.Button(options, text="Öffnen", command=self.open_folder).grid(row=0, column=3, padx=(6, 0))

        ttk.Label(options, text="Lokales Modell").grid(row=1, column=0, sticky="w")
        models = ttk.Combobox(options, textvariable=self.model, values=MODELS, state="readonly")
        models.grid(row=1, column=1, sticky="ew", padx=(0, 6), pady=5)
        setup_button = ttk.Button(options, text="Jetzt einrichten", command=self.setup)
        setup_button.grid(row=1, column=2, columnspan=2, sticky="ew")
        ttk.Label(options, text="Zusätzliche Begriffe").grid(row=2, column=0, sticky="w")
        terms = ttk.Entry(options, textvariable=self.terms)
        terms.grid(row=2, column=1, columnspan=3, sticky="ew")
        ttk.Label(options, text="Kommagetrennt · Modell wird bei Bedarf automatisch geladen").grid(row=3, column=1, sticky="w", pady=(3, 0))
        self.buttons += [target, browse, terms, setup_button]
        self.models = models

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

    def setup(self):
        self.cancel.clear()
        self.set_running(True)
        threading.Thread(target=self.process, args=((), None, self.model.get(), ()),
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
        extra = tuple(term.strip() for term in self.terms.get().split(",") if term.strip())
        self.finished = self.errors = 0
        self.outputs.clear()
        for path in self.files:
            self.tree.set(str(path), "status", "Wartet")
        self.progress.configure(maximum=len(self.files), value=0)
        self.set_running(True)
        self.status.set("Lokales Modell und OCR werden vorbereitet …")
        self.cancel.clear()
        threading.Thread(target=self.process, args=(tuple(self.files), directory, self.model.get(), extra),
                         daemon=True).start()

    def process(self, files, directory, model, extra):
        try:
            llm = prepare(model, self.cancel.is_set,
                          lambda detail: self.events.put(("status", detail)))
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
                if kind == "status":
                    if not self.cancel.is_set():
                        self.status.set(data[0])
                elif kind == "page":
                    path, page, total = data
                    self.tree.set(path, "status", f"Seite {page} / {total} wird untersucht")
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
                    elif kind == "done":
                        self.status.set(f"{self.finished - self.errors} exportiert · {self.errors} Fehler")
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
        self.models.configure(state="disabled" if running else "readonly")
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
    if "--self-test" in sys.argv:
        from smoke_test import run

        run()
    else:
        window = tk.Tk()
        App(window)
        window.mainloop()
