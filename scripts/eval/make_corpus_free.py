#!/usr/bin/env python3
"""Free-prose test corpus (German and English) with pixel-exact ground truth for Obelus.

This generator is independent of the detection rules: it has its own name pools and templates, it does not
import anything from the rules, and its documents are not shaped after the rule patterns. Personal data is
embedded in running sentences (letters, mails, notes, reports), not in labelled form fields only.
Everything is invented; the corpus may be shared freely (CC0) and is not checked in.

    python3 scripts/eval/make_corpus_free.py --out /tmp/free --seed 1 --count 20

Per document `NAME`, three PDF variants are written for the same layout:
    NAME_text.pdf   real text layer (reportlab)
    NAME_scan.pdf   image-only: slight rotation, blur, noise, uneven light, JPEG
    NAME_photo.pdf  image-only: stronger rotation, perspective, shading, lower resolution, harder JPEG
and for each variant `NAME_<variant>.json` plus one mask per page `NAME_<variant>.p<N>.pgm`
(P5, one byte per pixel: 0 background, 255 ordinary text, 1..254 ids of secrets and decoys).
The JSON lists the secrets (`pii`: id, kind, text, page, pt) and the decoys (`decoys`: id, text, page).
Requires: Pillow, numpy, reportlab.
"""
import argparse
import io
import json
import math
import random
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen import canvas

DPI = 200
A4_PT = (595.276, 841.89)
PAGE_PX = (round(A4_PT[0] * DPI / 72), round(A4_PT[1] * DPI / 72))

FONT_DIRS = ["/usr/share/fonts/truetype/dejavu", "/usr/share/fonts/truetype/liberation", "/usr/share/fonts/truetype/crosextra", "/usr/share/fonts/truetype/freefont"]
FONT_FILES = [
    ("DejaVuSans.ttf", 1.0), ("DejaVuSerif.ttf", 1.0), ("LiberationSans-Regular.ttf", 1.0), ("LiberationSerif-Regular.ttf", 1.0),
    ("Carlito-Regular.ttf", 1.0), ("FreeSans.ttf", 1.0), ("FreeSerif.ttf", 1.0), ("LiberationMono-Regular.ttf", 1.0),
]


def find_fonts():
    found = []
    for name, _ in FONT_FILES:
        for d in FONT_DIRS:
            if (Path(d) / name).exists():
                found.append(str(Path(d) / name))
                break
    if not found:
        raise SystemExit("No TrueType fonts found; adjust FONT_DIRS.")
    return found


# ---------------------------------------------------------------- invented data (own pools)

DE_FIRST = ["Petra", "Klaus", "Sabine", "Wolfgang", "Monika", "Uwe", "Birgit", "Heiko", "Nadine", "Tobias", "Gisela", "Ralf", "Elke", "Dennis", "Anja", "Jens", "Marlene", "Florian", "Ulrike", "Kemal", "Agnieszka", "Dragan", "Svetlana", "Mehmet", "Ayse", "Lars"]
DE_LAST = ["Nowak", "Becker", "Hartmann", "Schulz", "Kaiser", "Vogel", "Albrecht", "Brandt", "Sommer", "Winkler", "Lorenz", "Pfeiffer", "Demir", "Kovač", "Petrović", "Zimmermann", "Engel", "Böhm", "Jäger", "Stein", "Ostermann", "Wiesner"]
EN_FIRST = ["James", "Olivia", "Liam", "Priya", "Connor", "Fatima", "Oliver", "Hannah", "Marcus", "Chloe", "Rajesh", "Siobhan", "Tyler", "Megan", "Wei", "Amara", "Declan", "Brooke", "Hamza", "Eleanor", "Isla", "Gareth"]
EN_LAST = ["Whitfield", "Okafor", "Patel", "McAllister", "Brennan", "Nakamura", "Hargreaves", "Delgado", "O'Connell", "Fitzgerald", "Thornton", "Banerjee", "Kowalczyk", "Abernathy", "Lindqvist", "Rahman", "Pemberton", "Castellano", "Ashworth", "Kim", "Harper", "Lawson"]
DE_STREETS = ["Gartenweg", "Ahornstraße", "Birkenallee", "Am Stadtpark", "Lessingstraße", "Kirchplatz", "Wiesenstieg", "Bergstraße", "Mozartring", "Im Wiesengrund", "Fliederweg", "Hafenstraße"]
DE_CITIES = [("50667", "Köln"), ("20095", "Hamburg"), ("70173", "Stuttgart"), ("44135", "Dortmund"), ("01067", "Dresden"), ("30159", "Hannover"), ("90402", "Nürnberg"), ("04109", "Leipzig"), ("55116", "Mainz"), ("48143", "Münster")]
UK_STREETS = ["Baker Street", "Elm Road", "Kingsway", "Victoria Lane", "Church Close", "Mill Road", "Station Avenue", "Willow Gardens", "Orchard Way", "High Street"]
UK_CITIES = [("London", "NW1 6XE"), ("Manchester", "M1 4BT"), ("Leeds", "LS1 5DL"), ("Bristol", "BS1 4DJ"), ("Glasgow", "G2 1RW"), ("Cardiff", "CF10 3AT"), ("Sheffield", "S1 2HE")]
US_STREETS = ["Maple Avenue", "Oak Street", "Lakeview Drive", "Cedar Court", "Sunset Boulevard", "Pine Ridge Road"]
US_CITIES = [("Springfield", "IL", "62704"), ("Portland", "OR", "97205"), ("Austin", "TX", "78701"), ("Columbus", "OH", "43215"), ("Denver", "CO", "80202")]
MAIL_DOMAINS = ["example.org", "mailbox.example", "post.example.net", "web-test.example", "firma.example"]
ORGS_DE = ["Nordlicht Versicherungen", "Stadtwerke Beispielstadt", "Praxis am Markt", "Hausverwaltung Grünwald", "Autohaus Lenz"]
ORGS_EN = ["Northwind Logistics", "Brightside Dental Practice", "Harbour Insurance", "Greenfield Housing Association", "Summit Fleet Services"]


def digits(rng, n):
    return "".join(rng.choice("0123456789") for _ in range(n))


def letters(rng, n):
    return "".join(rng.choice("ABCDEFGHJKLMNPRSTUVWXYZ") for _ in range(n))


def ascii_fold(s):
    for a, b in (("ä", "ae"), ("ö", "oe"), ("ü", "ue"), ("ß", "ss"), ("č", "c"), ("ć", "c"), ("'", ""), ("é", "e")):
        s = s.replace(a, b)
    return s.lower()


class Person:
    """One invented person with all kinds of details, in the style of one country."""

    def __init__(self, rng, lang, region):
        self.lang, self.region = lang, region
        first = rng.choice(DE_FIRST if lang == "de" else EN_FIRST)
        last = rng.choice(DE_LAST if lang == "de" else EN_LAST)
        self.first, self.last = first, last
        self.name = f"{first} {last}"
        self.formal_title = rng.choice(["Herr", "Frau"]) if lang == "de" else rng.choice(["Mr", "Ms", "Dr"])
        self.initial_name = f"{first} {rng.choice('ABCDEFGHJKLMNPRSTW')}. {last}" if lang == "en" and rng.random() < 0.35 else self.name
        self.email = f"{ascii_fold(first)}.{ascii_fold(last)}@{rng.choice(MAIL_DOMAINS)}"
        if lang == "de":
            street, (plz, city) = rng.choice(DE_STREETS), rng.choice(DE_CITIES)
            self.address = f"{street} {rng.randint(1, 98)}, {plz} {city}"
            area = rng.choice(["030", "040", "0221", "0511", "0711", "0351"])
            self.phone = rng.choice([f"{area} {digits(rng, 7)}", f"{area}/{digits(rng, 7)}", f"+49 {area[1:]} {digits(rng, 7)}", f"0{rng.choice(['151', '160', '171', '176'])} {digits(rng, 7)}"])
            d, m, y = rng.randint(1, 28), rng.randint(1, 12), rng.randint(1945, 2003)
            months = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"]
            self.dob = rng.choice([f"{d:02d}.{m:02d}.{y}", f"{d}. {months[m - 1]} {y}"])
            self.iban = "DE" + digits(rng, 2) + " " + " ".join(digits(rng, 4) for _ in range(4)) + " " + digits(rng, 2)
            self.id_label, self.id_value = rng.choice([
                ("Versichertennummer", f"{letters(rng, 1)}{digits(rng, 9)}"),
                ("Rentenversicherungsnummer", f"{digits(rng, 2)} {digits(rng, 6)} {letters(rng, 1)} {digits(rng, 3)}"),
                ("Steuer-ID", digits(rng, 11)),
                ("Personalausweisnummer", f"{letters(rng, 1)}{digits(rng, 2)}{letters(rng, 1)}{digits(rng, 5)}"),
            ])
            self.plate = rng.choice([f"{letters(rng, 1)}-{letters(rng, 2)} {rng.randint(1, 9999)}", f"{letters(rng, 2)}-{letters(rng, 2)} {rng.randint(10, 999)}", f"{letters(rng, 2)} {letters(rng, 2)} {rng.randint(10, 999)}"])
        else:
            if region == "us":
                city, state, zipc = rng.choice(US_CITIES)
                self.address = f"{rng.randint(10, 9999)} {rng.choice(US_STREETS)}, {city}, {state} {zipc}"
                self.phone = rng.choice([f"({rng.randint(201, 989)}) 555-{digits(rng, 4)}", f"{rng.randint(201, 989)}-555-{digits(rng, 4)}", f"+1 {rng.randint(201, 989)} 555 {digits(rng, 4)}"])
                d, m, y = rng.randint(1, 28), rng.randint(1, 12), rng.randint(1945, 2003)
                months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
                self.dob = rng.choice([f"{m:02d}/{d:02d}/{y}", f"{months[m - 1]} {d}, {y}"])
                self.iban = ""
                self.id_label, self.id_value = rng.choice([("SSN", f"{rng.randint(400, 649)}-{digits(rng, 2)}-{digits(rng, 4)}"), ("Passport No.", digits(rng, 9)), ("Driver licence number", f"{letters(rng, 1)}{digits(rng, 7)}")])
                self.plate = f"{rng.randint(1, 9)}{letters(rng, 3)}{digits(rng, 3)}"
            else:
                city, post = rng.choice(UK_CITIES)
                self.address = f"{rng.randint(1, 140)} {rng.choice(UK_STREETS)}, {city} {post}"
                self.phone = rng.choice([f"07{digits(rng, 3)} {digits(rng, 6)}", f"+44 7{digits(rng, 3)} {digits(rng, 6)}", f"020 7946 {digits(rng, 4)}", f"0161 496 {digits(rng, 4)}"])
                d, m, y = rng.randint(1, 28), rng.randint(1, 12), rng.randint(1945, 2003)
                months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
                self.dob = rng.choice([f"{d:02d}/{m:02d}/{y}", f"{d} {months[m - 1]} {y}"])
                self.iban = "GB" + digits(rng, 2) + " " + letters(rng, 4) + " " + " ".join(digits(rng, 4) for _ in range(3)) + " " + digits(rng, 2)
                self.id_label, self.id_value = rng.choice([
                    ("National Insurance number", f"{rng.choice('ABCEHJLMNOPRSTWXY')}{rng.choice('ABCEHJLMNPRSTWXY')} {digits(rng, 2)} {digits(rng, 2)} {digits(rng, 2)} {rng.choice('ABCD')}"),
                    ("NHS number", f"{digits(rng, 3)} {digits(rng, 3)} {digits(rng, 4)}"),
                    ("Passport number", digits(rng, 9)),
                ])
                self.plate = f"{letters(rng, 2)}{rng.randint(10, 99)} {letters(rng, 3)}"


# ---------------------------------------------------------------- text templates
# A sentence is a list of parts: str (ordinary), ("pii", kind, text) or ("decoy", text).

def P(kind, text):
    return ("pii", kind, text)


def D(text, ambiguous=False):
    return ("decoy", text, ambiguous)


def sentences_de(rng, p, q, org):
    amt = f"{rng.randint(12, 980)},{digits(rng, 2)} Euro"
    return [
        ["Ich habe gestern mit ", P("person", p.name), " telefoniert und alles Weitere besprochen."],
        ["Bitte schicken Sie die Unterlagen an ", P("address", p.address), "."],
        ["Sie erreichen ", P("person", q.name), " unter der Nummer ", P("phone", q.phone), ", am besten vormittags."],
        ["Die Rechnung über ", D(amt), " ist bis zum ", D("Ende des Monats"), " zu begleichen."],
        ["Meine Kontonummer lautet ", P("bank", p.iban), ", die Abbuchung erfolgt monatlich."],
        ["Zur Rückfrage schreiben Sie mir bitte an ", P("email", p.email), "."],
        ["Das Fahrzeug mit dem Kennzeichen ", P("plate", p.plate), " stand am Morgen vor dem Haus."],
        ["Geboren wurde ", P("person", q.name), " am ", P("date", q.dob), " in ", D("Düsseldorf"), "."],
        [f"Bitte halten Sie Ihre ", ("pii_id", p), " bereit."],
        ["Der Termin ist am ", D("12.03.2026", True), " um ", D("14:30 Uhr"), " in Raum ", D("B 204"), "."],
        ["Laut ", D("§ 12 Abs. 3"), " besteht eine Frist von ", D("14 Tagen"), "."],
        ["Die Sachbearbeiterin ", P("person", q.name), " wohnt nach eigenen Angaben in ", P("address", q.address), "."],
        ["Artikel ", D("48-2210-B"), " wurde mit ", D("19 %"), " Mehrwertsteuer berechnet."],
        ["Vielen Dank an ", org, " für die schnelle Hilfe, auch im Namen von ", P("person", q.name), "."],
        ["Die Software ist in Version ", D("2.4.1"), " installiert, die Seriennummer steht auf dem Gerät."],
        [P("person", p.name), " hat den Schaden am ", D("Dienstagabend"), " gemeldet und bittet um Rückruf unter ", P("phone", p.phone), "."],
    ]


def sentences_en(rng, p, q, org):
    amt = rng.choice([f"£{rng.randint(12, 980)}.{digits(rng, 2)}", f"${rng.randint(12, 980)}.{digits(rng, 2)}"])
    return [
        ["I spoke with ", P("person", p.initial_name), " yesterday and we agreed on the next steps."],
        ["Please send the paperwork to ", P("address", p.address), "."],
        ["You can reach ", P("person", q.name), " on ", P("phone", q.phone), ", ideally before noon."],
        ["The invoice for ", D(amt), " is due by the ", D("end of the month"), "."],
        ["My account number is ", P("bank", p.iban or p.phone), ", payments leave on the first of the month."] if p.iban else ["Please confirm by replying to ", P("email", p.email), "."],
        ["For questions, write to me at ", P("email", p.email), "."],
        ["The vehicle with the registration ", P("plate", p.plate), " was parked in front of the house all morning."],
        ["", P("person", q.name), " was born on ", P("date", q.dob), " and has lived in ", D("the district"), " ever since."],
        ["Please have your ", ("pii_id", p), " ready when you call."],
        ["The appointment is on ", D("12 March 2026", True), " at ", D("2:30 pm"), " in room ", D("B 204"), "."],
        ["Under ", D("section 12(3)"), " the deadline is ", D("14 days"), "."],
        ["The case officer, ", P("person", q.name), ", told us that they live at ", P("address", q.address), "."],
        ["Item ", D("48-2210-B"), " was charged at ", D("20 %"), " VAT."],
        ["Many thanks to ", org, " for the quick help, also on behalf of ", P("person", q.name), "."],
        ["The software is installed in version ", D("2.4.1"), "; the serial number is on the device."],
        ["", P("person", p.name), " reported the damage on ", D("Tuesday evening"), " and asks for a call back on ", P("phone", p.phone), "."],
    ]



def sentences_alt_de(rng, p, q, org):
    """Second template set with different wording (written after the rules were frozen)."""
    return [
        ["Wir haben den Fall von ", P("person", p.name), " noch einmal geprüft, bitte melden Sie sich per Handy: ", P("phone", p.phone), "."],
        ["Nach dem Umzug wohnt ", P("person", q.name), " jetzt in der ", P("address", p.address), "."],
        ["Mein Kfz, ", P("plate", p.plate), ", steht seit Montag in der Werkstatt von ", org, "."],
        ["Die Überweisung ging an ", P("bank", q.iban), " (Konto von ", P("person", q.name), ")."],
        ["Schreiben Sie uns gern eine Nachricht: ", P("email", q.email), " oder rufen Sie ", P("phone", q.phone), " an."],
        ["Die Anmeldung läuft auf den Namen ", P("person", p.name), ", Jahrgang ", P("date", p.dob), "."],
        ["Unter ", ("pii_id", q), " finden Sie den Vorgang."],
        ["Die Summe von ", D(f"{rng.randint(100, 900)},{digits(rng, 2)} Euro"), " wurde am ", D("Donnerstag"), " verbucht."],
        ["Der Zug ", D("ICE 1234"), " fährt um ", D("08:15 Uhr"), " ab Gleis ", D("7"), "."],
        ["Bestellnummer ", D(f"B-{digits(rng, 8)}"), " wurde versandt, die Sendung wiegt ", D("2,4 kg"), "."],
    ]


def sentences_alt_en(rng, p, q, org):
    return [
        ["We looked at the file for ", P("person", p.name), " again; if anything comes up, text my mobile ", P("phone", p.phone), "."],
        ["Since the move, ", P("person", q.name), " has been living at ", P("address", p.address), "."],
        ["My car, plate ", P("plate", p.plate), ", has been at the garage of ", org, " since Monday."],
        ["The transfer went to ", P("bank", q.iban or q.phone), " (account of ", P("person", q.name), ")."] if q.iban else ["Drop us a line at ", P("email", q.email), "."],
        ["Write to us at ", P("email", q.email), " or ring ", P("phone", q.phone), "."],
        ["The booking is under the name ", P("person", p.name), ", date of birth ", P("date", p.dob), "."],
        ["Your ", ("pii_id", q), " identifies the case."],
        ["The total of ", D(f"${rng.randint(100, 900)}.{digits(rng, 2)}"), " was booked on ", D("Thursday"), "."],
        ["Train ", D("EC 1234"), " leaves at ", D("08:15"), " from platform ", D("7"), "."],
        ["Order ", D(f"B-{digits(rng, 8)}"), " has shipped; the parcel weighs ", D("2.4 kg"), "."],
    ]


def build_document(rng, lang, region, templates="main"):
    p, q = Person(rng, lang, region), Person(rng, lang, region)
    while q.name == p.name:
        q = Person(rng, lang, region)
    org = rng.choice(ORGS_DE if lang == "de" else ORGS_EN)
    fn = {("main", "de"): sentences_de, ("main", "en"): sentences_en, ("alt", "de"): sentences_alt_de, ("alt", "en"): sentences_alt_en}[(templates, lang)]
    pool = fn(rng, p, q, org)
    pool = [s for s in pool if s]
    body = rng.sample(pool, rng.randint(min(10, len(pool)), len(pool)))
    if templates == "alt":
        body = body + rng.sample(pool, rng.randint(3, len(pool)))
    paragraphs = []
    if lang == "de":
        paragraphs.append(["Sehr geehrte Damen und Herren,"] if rng.random() < 0.5 else [f"Guten Tag {p.formal_title} ", P("person", p.last), ","])
        closing = ["Mit freundlichen Grüßen", P("person", p.name)]
    else:
        paragraphs.append(["Dear Sir or Madam,"] if rng.random() < 0.5 else [f"Dear {p.formal_title} ", P("person", p.last), ","])
        closing = ["Kind regards", P("person", p.name)] if rng.random() < 0.7 else ["Best wishes,", P("person", p.initial_name)]
    # Group sentences into paragraphs of 2 to 4.
    i = 0
    while i < len(body):
        n = rng.randint(2, 4)
        para = []
        for s in body[i:i + n]:
            para.extend(s)
            para.append(" ")
        paragraphs.append(para)
        i += n
    paragraphs.append([closing[0] + "\n", closing[1]] if lang else closing)
    # Resolve id placeholders.
    resolved = []
    for para in paragraphs:
        out = []
        for part in para:
            if isinstance(part, tuple) and part[0] == "pii_id":
                owner = part[1]
                out.extend([owner.id_label + " ", P("id", owner.id_value)])
            else:
                out.append(part)
        resolved.append(out)
    return resolved


# ---------------------------------------------------------------- layout and rendering

def wrap_words(paragraphs):
    """Flatten parts into words: (text, tag, glued) with tag None, ('pii', kind, group, text) or ('decoy', ...).
    `glued` means no space before the word (punctuation right after a value)."""
    out, group = [], 0
    for para in paragraphs:
        words = []
        prev_open = False  # previous part ended without whitespace
        for part in para:
            if isinstance(part, str):
                chunks = part.replace("\n", " \n ").split(" ")
                first = True
                for chunk in chunks:
                    if not chunk:
                        first = False
                        continue
                    words.append((chunk, None, first and prev_open and not part.startswith(" ")))
                    first = False
                prev_open = bool(part) and not part.endswith((" ", "\n"))
            else:
                group += 1
                kind = part[0]
                text = part[2] if kind == "pii" else part[1]
                tag = ("pii", part[1], group, text) if kind == "pii" else ("decoy", None, group, text, part[2])
                for i, w in enumerate(text.split(" ")):
                    words.append((w, tag, False))
                prev_open = True
        out.append(words)
    return out


def layout(paragraphs, font_path, size_pt, rng):
    """Lines of words with pixel positions at DPI. Returns pages: list of list of (text, tag, x, y_top, size_px)."""
    size_px = size_pt * DPI / 72
    font = ImageFont.truetype(font_path, round(size_px))
    space = font.getlength(" ")
    margin_x, margin_top = round(PAGE_PX[0] * 0.12), round(PAGE_PX[1] * 0.10)
    width = PAGE_PX[0] - 2 * margin_x
    line_h = size_px * rng.choice([1.25, 1.35, 1.5])
    pages, page, y = [], [], margin_top
    for words in wrap_words(paragraphs):
        x, line = 0.0, []
        lines = []
        for text, tag, glued in words:
            if text == "\n":
                lines.append(line)
                line, x = [], 0.0
                continue
            w = font.getlength(text)
            if glued and line:
                x -= space
            elif x and x + w > width:
                lines.append(line)
                line, x = [], 0.0
            line.append((text, tag, margin_x + x))
            x += w + space
        lines.append(line)
        for ln in lines:
            if y + line_h > PAGE_PX[1] - margin_top:
                pages.append(page)
                page, y = [], margin_top
            for text, tag, x0 in ln:
                page.append((text, tag, x0, y, size_px))
            y += line_h
        y += line_h * 0.6
    pages.append(page)
    return pages


def draw_page(words, font_path):
    """Gray page image and mask. Mask: 255 ordinary text, otherwise the id of a secret or decoy."""
    img = Image.new("L", PAGE_PX, 255)
    mask = Image.new("L", PAGE_PX, 0)
    d, m = ImageDraw.Draw(img), ImageDraw.Draw(mask)
    m.fontmode = "1"
    for text, tag, x, y, px in words:
        font = ImageFont.truetype(font_path, round(px))
        d.text((x, y), text, font=font, fill=0)
        m.text((x, y), text, font=font, fill=255 if tag is None else 0)
    return img, mask


def draw_ids(words, font_path, ids):
    """Mask with ids. `ids` maps group -> id."""
    mask = Image.new("L", PAGE_PX, 0)
    m = ImageDraw.Draw(mask)
    m.fontmode = "1"
    for text, tag, x, y, px in words:
        font = ImageFont.truetype(font_path, round(px))
        m.text((x, y), text, font=font, fill=255 if tag is None else ids[tag[2]])
    return mask


def degrade(img, mask, rng, level):
    """Scanner or camera simulation. Returns (image, mask, dpi). The mask follows every geometric step."""
    bg = 255
    if level == "scan":
        angle, blur, noise, q, scale = rng.uniform(-2.5, 2.5), rng.uniform(0.4, 0.9), rng.uniform(4, 9), rng.randint(55, 85), 1.0
    else:
        angle, blur, noise, q, scale = rng.uniform(-4.5, 4.5), rng.uniform(0.8, 1.5), rng.uniform(8, 14), rng.randint(35, 60), 0.75
    img = img.rotate(angle, resample=Image.BICUBIC, fillcolor=bg)
    mask = mask.rotate(angle, resample=Image.NEAREST, fillcolor=0)
    if level == "photo":
        w, h = img.size
        j = lambda: rng.uniform(-0.02, 0.02)
        quad = (j() * w, j() * h, j() * w, h * (1 + j()), w * (1 + j()), h * (1 + j()), w * (1 + j()), j() * h)
        img = img.transform(img.size, Image.QUAD, quad, resample=Image.BICUBIC, fillcolor=bg)
        mask = mask.transform(mask.size, Image.QUAD, quad, resample=Image.NEAREST, fillcolor=0)
    if scale != 1.0:
        size = (round(img.width * scale), round(img.height * scale))
        img = img.resize(size, Image.LANCZOS)
        mask = mask.resize(size, Image.NEAREST)
    img = img.filter(ImageFilter.GaussianBlur(blur))
    a = np.asarray(img).astype(np.float32)
    h, w = a.shape
    yy, xx = np.mgrid[0:h, 0:w]
    # Uneven light: a linear gradient and a vignette (stronger for photos).
    strength = 0.10 if level == "scan" else 0.28
    gx, gy = rng.uniform(-1, 1), rng.uniform(-1, 1)
    shade = 1.0 - strength * ((gx * xx / w + gy * yy / h) * 0.5 + 0.5) - 0.5 * strength * (((xx - w / 2) / w) ** 2 + ((yy - h / 2) / h) ** 2)
    a = a * shade + 8 * (1.0 - strength)
    a += np.random.default_rng(rng.randint(0, 2**31)).normal(0, noise, a.shape)
    img = Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))
    buf = io.BytesIO()
    img.save(buf, "JPEG", quality=q)
    return buf.getvalue(), mask, round(DPI * scale), img.size


def write_pgm(path, mask):
    with open(path, "wb") as f:
        f.write(f"P5\n{mask.width} {mask.height}\n255\n".encode())
        f.write(mask.tobytes())


def write_image_pdf(path, pages_jpeg, dpi):
    c = canvas.Canvas(str(path), pageCompression=1)
    for jpeg, size in pages_jpeg:
        w_pt, h_pt = size[0] * 72 / dpi, size[1] * 72 / dpi
        c.setPageSize((w_pt, h_pt))
        c.drawImage(__import__("reportlab.lib.utils", fromlist=["ImageReader"]).ImageReader(io.BytesIO(jpeg)), 0, 0, w_pt, h_pt)
        c.showPage()
    c.save()


def write_text_pdf(path, pages, font_path, name):
    pdfmetrics.registerFont(TTFont(name, font_path))
    c = canvas.Canvas(str(path), pageCompression=1)
    k = 72 / DPI
    for words in pages:
        c.setPageSize((PAGE_PX[0] * k, PAGE_PX[1] * k))
        for text, tag, x, y, px in words:
            c.setFont(name, px * k)
            # The PIL text origin is the top of the ascent box; the baseline is one ascent below it.
            ascent = ImageFont.truetype(font_path, round(px)).getmetrics()[0]
            c.drawString(x * k, (PAGE_PX[1] - (y + ascent)) * k, text)
        c.showPage()
    c.save()


def make_one(out, stem, rng, lang, fonts, serial, templates="main"):
    region = "de" if lang == "de" else rng.choice(["uk", "us"])
    paragraphs = build_document(rng, lang, region, templates)
    font_path = rng.choice(fonts)
    size_pt = rng.choice([8, 9, 10, 10, 11, 11, 12, 12, 14])
    pages = layout(paragraphs, font_path, size_pt, rng)
    # Assign ids per secret or decoy group (1..254).
    groups = {}
    for words in pages:
        for text, tag, *_ in words:
            if tag is not None:
                groups.setdefault(tag[2], tag)
    ids = {g: i + 1 for i, g in enumerate(sorted(groups))}
    if len(ids) > 250:
        raise SystemExit("too many groups on a document")
    truth_pii, truth_decoys = [], []
    for g, tag in sorted(groups.items()):
        page = next(i for i, words in enumerate(pages) if any(t is not None and t[2] == g for _, t, *_ in words))
        if tag[0] == "pii":
            truth_pii.append({"id": ids[g], "kind": tag[1], "text": tag[3], "page": page, "pt": size_pt})
        else:
            truth_decoys.append({"id": ids[g], "text": tag[3], "page": page, "ambiguous": tag[4]})
    variants = {}
    clean = [(draw_page(words, font_path)[0], draw_ids(words, font_path, ids)) for words in pages]
    # Text variant: mask at 200 dpi, rendered by the evaluator at the same scale.
    write_text_pdf(out / f"{stem}_text.pdf", pages, font_path, f"F{serial}")
    variants["text"] = ([m for _, m in clean], DPI)
    for level in ("scan", "photo"):
        jpgs, masks, dpi = [], [], DPI
        for img, mask in clean:
            jpeg, m2, dpi, size = degrade(img, mask, rng, level)
            jpgs.append((jpeg, size))
            masks.append(m2)
        write_image_pdf(out / f"{stem}_{level}.pdf", jpgs, dpi)
        variants[level] = (masks, dpi)
    for variant, (masks, dpi) in variants.items():
        for n, mask in enumerate(masks):
            write_pgm(out / f"{stem}_{variant}.p{n}.pgm", mask)
        meta = {"lang": lang, "region": region, "variant": variant, "dpi": dpi, "font": Path(font_path).name, "size_pt": size_pt,
                "pages": len(masks), "pii": truth_pii, "decoys": truth_decoys}
        (out / f"{stem}_{variant}.json").write_text(json.dumps(meta, ensure_ascii=False, indent=1), encoding="utf-8")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--count", type=int, default=20, help="documents per language")
    ap.add_argument("--templates", choices=["main", "alt"], default="main", help="alt: second set of sentences with different wording")
    args = ap.parse_args()
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    fonts = find_fonts()
    rng = random.Random(args.seed)
    serial = 0
    for lang in ("de", "en"):
        for i in range(args.count):
            serial += 1
            make_one(out, f"{lang}{args.seed:02d}{args.templates[0]}_{i:03d}", rng, lang, fonts, serial, args.templates)
    print(f"{args.count * 2} documents x 3 variants in {out}")


if __name__ == "__main__":
    main()
