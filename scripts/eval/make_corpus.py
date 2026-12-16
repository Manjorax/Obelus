#!/usr/bin/env python3
"""Erzeugt ein synthetisches deutsches Testkorpus (PDFs + Lösungs-JSON) für Schwest.

Alle Texte und Personen sind frei erfunden (Zufall mit festem Startwert). Das Korpus
darf frei weitergegeben werden (CC0). Es wird nicht ins Repo eingecheckt, sondern bei
Bedarf neu erzeugt:

    python3 scripts/eval/make_corpus.py --out /tmp/korpus --count 60 [--scan]

Je Dokument entsteht `NAME.pdf` und `NAME.json` mit
    {"pii": [{"text": ..., "kind": ...}], "decoys": [...]}.
`--scan` rastert zusätzlich jede Seite (leichtes Rauschen, kleine Drehung) zu einem
Bild-PDF `NAME_scan.pdf` ohne Textebene, um die OCR zu prüfen.
"""
import argparse
import json
import random
from pathlib import Path

from reportlab.lib.pagesizes import A4
from reportlab.pdfgen import canvas

VORNAMEN = ["Anna", "Jürgen", "Björn", "Zoë", "Hans-Peter", "Mareike", "Özlem", "Thorsten", "Aylin", "Ingrid", "Lukas", "Sören", "Hülya", "Matthias", "Käthe", "Dieter", "Jana", "Rüdiger", "Fatma", "Christoph"]
NACHNAMEN = ["Müller", "Schmidt", "Weiß", "Größmann", "Öztürk", "Kowalski", "Bäcker", "von der Heide", "Schröder", "Nguyen", "Fuchs", "Hoffmann", "Thießen", "Krüger", "Yildirim", "Lehmann", "Straßer", "Köhler", "Meyer-Lüdenscheid", "Wagner"]
STRASSEN = ["Hauptstraße", "Am Mühlenweg", "Lindenallee", "Schloßstraße", "Bahnhofstraße", "Gartenstieg", "Königsberger Straße", "Über den Höfen", "Karl-Liebknecht-Straße", "Südring"]
ORTE = [("10115", "Berlin"), ("80331", "München"), ("50667", "Köln"), ("04109", "Leipzig"), ("70173", "Stuttgart"), ("28195", "Bremen"), ("01067", "Dresden"), ("24103", "Kiel"), ("90402", "Nürnberg"), ("99084", "Erfurt")]
DOMAINS = ["beispiel.de", "mail.example.org", "web-test.de", "firma-gmbh.example"]
FIRMEN = ["Nordlicht Versicherungen AG", "Stadtwerke Beispielstadt", "Bürgeramt Mitte", "Praxis Dr. Sommer", "Hausverwaltung Grünwald GmbH", "Jobcenter Beispielkreis"]


def digits(rng, n):
    return "".join(rng.choice("0123456789") for _ in range(n))


def person(rng):
    v, n = rng.choice(VORNAMEN), rng.choice(NACHNAMEN)
    ort = rng.choice(ORTE)
    local = (v + "." + n).lower().replace(" ", "").replace("ö", "oe").replace("ü", "ue").replace("ä", "ae").replace("ß", "ss")
    if rng.random() < 0.25:  # Umlaut direkt in der Adresse
        local = (v + "." + n).lower().replace(" ", "")
    street = f"{rng.choice(STRASSEN)} {rng.randint(1, 120)}"
    area = rng.choice(["030", "089", "0221", "0341", "0711", "0421", "0351", "0431", "0911", "0361"])
    phone = rng.choice([
        f"{area} {digits(rng, 7)}",
        f"{area}/{digits(rng, 7)}",
        f"{area}-{digits(rng, 7)}",
        f"+49 {area[1:]} {digits(rng, 7)}",
        f"+49 (0){area[1:]} {digits(rng, 7)}",
        f"({area}) {digits(rng, 7)}",
        f"{area} / {digits(rng, 3)} {digits(rng, 2)} {digits(rng, 2)}",
        f"+49-{area[1:]}-{digits(rng, 7)}",
        f"0{rng.choice(['151', '160', '171', '176'])} {digits(rng, 8)}",
    ])
    iban_digits = digits(rng, 20)
    iban = "DE" + digits(rng, 2) + " " + " ".join(iban_digits[i : i + 4] for i in range(0, 20, 4))
    day, month, year = rng.randint(1, 28), rng.randint(1, 12), rng.randint(1940, 2005)
    monate = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"]
    dob_long = f"{day}. {monate[month - 1]} {year}"
    return {
        "name": f"{v} {n}", "vorname": v, "nachname": n,
        "street": street, "zip": ort[0], "city": ort[1],
        "email": f"{local}@{rng.choice(DOMAINS)}", "phone": phone, "iban": iban,
        "dob": f"{day:02d}.{month:02d}.{year}" if rng.random() < .7 else dob_long,
        "card": " ".join(digits(rng, 4) for _ in range(4)),
        "steuerid": f"{digits(rng, 2)} {digits(rng, 3)} {digits(rng, 3)} {digits(rng, 3)}",
        "kundennr": f"K-{digits(rng, 3)}-{digits(rng, 5)}",
        "aktenzeichen": f"{rng.choice(['AZ', 'II', 'VG'])} {rng.randint(1, 99)}/{rng.randint(15, 25)}-{digits(rng, 4)}",
        "versnr": f"{digits(rng, 2)} {digits(rng, 6)} {rng.choice('ABKMW')} {digits(rng, 3)}",
        "ausweis": f"{rng.choice('LTCFGH')}{digits(rng, 2)}{rng.choice('RKXZ')}{digits(rng, 2)}{rng.choice('TKLM')}{digits(rng, 1)}",
    }


def money(rng):
    return f"{rng.randint(1, 9)}.{digits(rng, 3)},{digits(rng, 2)} €"


def doc_brief(rng, p):
    firma = rng.choice(FIRMEN)
    lines = [
        (firma, "h"), ("", "p"),
        (p["name"], "p"), (p["street"], "p"), (f"{p['zip']} {p['city']}", "p"), ("", "p"),
        (f"Kundennummer: {p['kundennr']}", "p"),
        (f"Ihr Zeichen: {p['aktenzeichen']}", "p"), ("", "p"),
        (f"Sehr geehrte{'r Herr' if rng.random() < .5 else ' Frau'} {p['nachname']},", "p"), ("", "p"),
        ("vielen Dank für Ihr Schreiben vom 3. Mai. Wir haben Ihren Antrag gemäß § 15 Abs. 2 geprüft.", "p"),
        (f"Die Bearbeitung dauert voraussichtlich 3-5 Werktage. Der Betrag von {money(rng)} wird", "p"),
        (f"auf Ihr Konto {p['iban']} überwiesen. Rückfragen erreichen Sie unter {p['phone']}", "p"),
        (f"oder per E-Mail an {p['email']}. Unsere Sprechzeiten sind 08:30 Uhr bis 16:00 Uhr.", "p"),
        ("", "p"), ("Mit freundlichen Grüßen", "p"), (f"Ihr Team der {firma}", "p"),
    ]
    pii = [("name", p["name"]), ("address", p["street"]), ("address", f"{p['zip']} {p['city']}"), ("id", p["kundennr"]), ("id", p["aktenzeichen"]),
           ("iban", p["iban"]), ("phone", p["phone"]), ("email", p["email"]), ("name", p["nachname"])]
    decoys = ["§ 15 Abs. 2", "3-5 Werktage", "08:30 Uhr", "16:00 Uhr"]
    return lines, pii, decoys


def doc_rechnung(rng, p):
    firma = rng.choice(FIRMEN)
    pos = [(f"Art.-Nr. {rng.randint(1000, 9999)}", money(rng)) for _ in range(3)]
    lines = [(f"Rechnung {rng.randint(2020, 2025)}-{digits(rng, 5)}", "h"), (f"von {firma}", "p"), ("", "p"),
             ("Rechnungsempfänger:", "p"), (p["name"], "p"), (p["street"], "p"), (f"{p['zip']} {p['city']}", "p"), ("", "p"),
             (f"Kunden-ID: {p['kundennr']}", "p"), ("", "p")]
    for a, b in pos:
        lines.append((f"{a}   Menge 2   {b}", "p"))
    lines += [("10000 Stück Verpackungsmaterial laut Rahmenvertrag", "p"), (f"Zahlung per Karte {p['card']}", "p")]
    lines += [("", "p"), (f"Gesamtbetrag inkl. 19 % MwSt.: {money(rng)}", "p"),
              (f"Zahlbar innerhalb von 14 Tagen auf IBAN {p['iban']} (BIC: GENODEF1ABC).", "p"),
              (f"Bei Fragen: Telefon {p['phone']}, {p['email']}", "p")]
    pii = [("name", p["name"]), ("address", p["street"]), ("address", f"{p['zip']} {p['city']}"), ("id", p["kundennr"]), ("iban", p["iban"]),
           ("phone", p["phone"]), ("email", p["email"]), ("card", p["card"])]
    decoys = ["19 %", "14 Tagen", "GENODEF1ABC", "10000 Stück"] + [a for a, _ in pos]
    return lines, pii, decoys


def doc_bescheid(rng, p):
    lines = [("Bescheid", "h"), (f"Aktenzeichen: {p['aktenzeichen']}", "p"), ("", "p"),
             (f"Antragsteller/in: {p['name']}, geboren am {p['dob']}", "p"),
             (f"wohnhaft: {p['street']}, {p['zip']} {p['city']}", "p"),
             (f"Steuer-ID: {p['steuerid']}", "p"),
             (f"Personalausweisnummer: {p['ausweis']}", "p"), ("", "p"),
             ("Der Antrag wird gemäß §§ 44 ff. SGB X bewilligt. Gegen diesen Bescheid kann innerhalb", "p"),
             ("eines Monats nach Bekanntgabe Widerspruch erhoben werden. Der Bewilligungszeitraum", "p"),
             (f"beträgt 12 Monate; der monatliche Zuschuss beläuft sich auf {money(rng)}.", "p")]
    pii = [("name", p["name"]), ("date", p["dob"]), ("address", p["street"]), ("address", f"{p['zip']} {p['city']}"), ("id", p["aktenzeichen"]),
           ("id", p["steuerid"]), ("id", p["ausweis"])]
    decoys = ["§§ 44 ff. SGB X", "12 Monate"]
    return lines, pii, decoys


def doc_arztbrief(rng, p):
    lines = [("Arztbrief", "h"), (rng.choice(FIRMEN), "p"), ("", "p"),
             (f"Patient: {p['name']}  (geb. {p['dob']})", "p"),
             (f"Versicherungsnummer: {p['versnr']}", "p"),
             (f"Anschrift: {p['street']}, {p['zip']} {p['city']}", "p"), ("", "p"),
             ("Diagnose: Z. n. Appendektomie 2019, aktuell unauffälliger Verlauf.", "p"),
             ("Blutdruck 120/80 mmHg, Puls 72/min, Temperatur 36,8 °C.", "p"),
             (f"Rückfragen unter Tel. {p['phone']}.", "p")]
    pii = [("name", p["name"]), ("date", p["dob"]), ("id", p["versnr"]), ("address", p["street"]), ("address", f"{p['zip']} {p['city']}"), ("phone", p["phone"])]
    decoys = ["120/80 mmHg", "72/min", "36,8 °C"]
    return lines, pii, decoys


def doc_tabelle(rng, p):
    """Werte stehen in Spalten neben den Beschriftungen (Formularstil)."""
    rows = [("Name", p["name"], "name"), ("Geburtsdatum", p["dob"], "date"), ("Straße", p["street"], "address"),
            ("PLZ / Ort", f"{p['zip']} {p['city']}", "address"), ("Telefon", p["phone"], "phone"), ("E-Mail", p["email"], "email"),
            ("IBAN", p["iban"], "iban"), ("Steuernummer", f"{digits(rng, 3)}/{digits(rng, 3)}/{digits(rng, 5)}", "id"),
            ("Kundennummer", p["kundennr"], "id")]
    lines = [("Anmeldeformular", "h"), ("", "p")] + [(f"{k}:\t{v}", "t") for k, v, _ in rows] + [("", "p"), ("Bitte vollständig und in Druckbuchstaben ausfüllen. Stand: Version 2.3.1", "p")]
    pii = [(kind, v) for _, v, kind in rows]
    return lines, pii, ["Version 2.3.1"]


def doc_mehrseitig(rng, p):
    lines = [("Mietvertrag", "h"), ("", "p"),
             (f"zwischen {rng.choice(FIRMEN)} (Vermieter) und {p['name']} (Mieter),", "p"),
             (f"künftige Anschrift des Mieters: {p['street']}, {p['zip']} {p['city']}.", "p"), ("", "p")]
    for i in range(1, 60):
        lines.append((f"§ {i} Die Miete beträgt {money(rng)} pro Monat und ist bis zum 3. Werktag zu zahlen.", "p"))
        if i == 30:
            lines.append((f"Kontaktperson Mieter: {p['name']}, erreichbar unter {p['email']} oder {p['phone']}.", "p"))
    pii = [("name", p["name"]), ("address", p["street"]), ("address", f"{p['zip']} {p['city']}"), ("email", p["email"]), ("phone", p["phone"])]
    return lines, pii, ["§ 12 Die Miete", "3. Werktag"]


GENERATORS = [doc_brief, doc_rechnung, doc_bescheid, doc_arztbrief, doc_tabelle, doc_mehrseitig]


def render(path, lines, rng):
    c = canvas.Canvas(str(path), pagesize=A4)
    font = rng.choice(["Helvetica", "Times-Roman", "Courier"])
    size = rng.choice([9, 10, 11, 12])
    w, h = A4
    y = h - 60
    for text, kind in lines:
        if y < 60:
            c.showPage()
            y = h - 60
        if kind == "h":
            c.setFont({"Times-Roman": "Times-Bold"}.get(font, font + "-Bold"), size + 6)
            c.drawString(60, y, text)
            y -= (size + 6) * 1.8
            continue
        c.setFont(font, size)
        if kind == "t" and "\t" in text:
            k, v = text.split("\t", 1)
            c.drawString(60, y, k)
            c.drawString(260, y, v)
        else:
            c.drawString(60, y, text)
        y -= size * 1.5
    c.save()


def make_scan(src, dst, rng):
    import pypdfium2 as pdfium
    from PIL import Image, ImageFilter
    pdf = pdfium.PdfDocument(str(src))
    images = []
    for page in pdf:
        img = page.render(scale=200 / 72).to_pil().convert("L")
        img = img.rotate(rng.uniform(-1.2, 1.2), expand=False, fillcolor=255).filter(ImageFilter.GaussianBlur(0.7))
        px = img.load()
        for _ in range(img.width * img.height // 150):
            x, yy = rng.randrange(img.width), rng.randrange(img.height)
            px[x, yy] = max(0, px[x, yy] - rng.randint(30, 120))
        images.append(img.convert("RGB"))
    images[0].save(dst, save_all=True, append_images=images[1:], resolution=200)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--count", type=int, default=60)
    ap.add_argument("--seed", type=int, default=20241216)
    ap.add_argument("--scan", action="store_true")
    a = ap.parse_args()
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    rng = random.Random(a.seed)
    for i in range(a.count):
        gen = GENERATORS[i % len(GENERATORS)]
        p = person(rng)
        lines, pii, decoys = gen(rng, p)
        name = f"{i:03d}_{gen.__name__[4:]}"
        render(out / f"{name}.pdf", lines, rng)
        truth = {"pii": [{"kind": k, "text": t} for k, t in pii], "decoys": decoys}
        (out / f"{name}.json").write_text(json.dumps(truth, ensure_ascii=False, indent=1), encoding="utf-8")
        if a.scan:
            make_scan(out / f"{name}.pdf", out / f"{name}_scan.pdf", rng)
            (out / f"{name}_scan.json").write_text(json.dumps(truth, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"{a.count} Dokumente in {out}")


if __name__ == "__main__":
    main()
