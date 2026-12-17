//! Feste Muster, Textindex und Zuordnung von Fundstellen zu Seitenbereichen.
use crate::geom::{Lines, Rect};
use crate::llm::Finding;
use crate::marks::{normalize, Kind};
use crate::{Cancel, Error, Result};
use fancy_regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("gültiges Muster")
}

/// Ab diesem Index in `patterns()` wird zeilenweise gesucht (alle Muster, keines geht über Zeilen).
const LINE_PATTERNS_FROM: usize = 0;

fn patterns() -> &'static [Regex] {
    static CELL: OnceLock<Vec<Regex>> = OnceLock::new();
    CELL.get_or_init(|| {
        vec![
            re(r"(?i)[\w.%+\-]+[ \t]*@[ \t]*[\w.\-]+[ \t]*\.[ \t]*[a-z]{2,}\b"),
            re(r"(?<!\w)[A-Z]{2}\d{2}(?:[ ]?[A-Z0-9]){11,30}(?!\w)"),
            re(r"(?<!\w)(?:\+\d{1,3}|00\d{1,3}|0\d)(?:[ ()/\-]*\d){6,14}(?!\w)"),
            re(r"\b\d{1,2}[./-]\d{1,2}[./-](?:19|20)\d{2}\b"),
            // Datum mit Monatsnamen, etwa "12. März 1984".
            re(concat!(
                r"(?i)(?<![\w])\d{1,2}\.?[ \t]*(?:januar|februar|märz|maerz|april|mai|juni|juli|august|september|oktober|november|dezember|",
                r"jan|feb|mär|mrz|apr|jun|jul|aug|sep|sept|okt|nov|dez)\.?[ \t]*(?:19|20)\d{2}(?!\d)"
            )),
            // Kartennummern mit 16 Ziffern in Vierergruppen.
            re(r"(?<![\w-])(?:\d{4}[ -]){3}\d{4}(?![\w-])"),
            // Straße mit Hausnummer, etwa "Königsberger Straße 112a", "Karl-Liebknecht-Straße 3" oder "Am Mühlenweg 42".
            re(concat!(
                r"(?-i:\b(?:[A-ZÄÖÜÀ-ÖØ-Þ][A-Za-zÀ-ÖØ-öø-ÿ-]*(?:stra(?:ß|ss)e|str\.|weg|allee|platz|gasse|ring|damm|ufer|chaussee|stieg|steig|pfad)|",
                r"(?:[A-ZÄÖÜÀ-ÖØ-Þ][A-Za-zÀ-ÖØ-öø-ÿ.'-]*[ \t]+){1,2}(?:Stra(?:ß|ss)e|Str\.|Weg|Allee|Platz|Gasse|Ring|Damm|Ufer|Chaussee|Stieg|Steig|Pfad)|",
                r"[A-ZÄÖÜÀ-ÖØ-Þ][A-Za-zÀ-ÖØ-öø-ÿ]*(?:-[A-ZÄÖÜÀ-ÖØ-Þ][A-Za-zÀ-ÖØ-öø-ÿ]*)*-(?:Stra(?:ß|ss)e|Weg|Allee|Platz|Gasse|Ring|Damm|Ufer|Chaussee)|",
                r"(?:Am|An der|An den|Auf dem|Auf der|Im|In der|Zum|Zur|Über den|Unter den)[ \t]+[A-ZÄÖÜÀ-ÖØ-Þ][A-Za-zÀ-ÖØ-öø-ÿ-]+)",
                r"[ \t]+\d{1,4}(?:[ \t]?[a-zA-Z])?(?![\w]))"
            )),
            // Datum mit zweistelligem Jahr ("11.01.64"): nur mit Geburts-Beschriftung davor (siehe plausible_dob).
            re(r"(?<![\w.,])(?:0[1-9]|[12]\d|3[01])\.(?:0[1-9]|1[0-2])\.\d{2}(?![\w]|[.,]\d)"),
            // Rentenversicherungsnummer: Bereich, Geburtsdatum, Buchstabe, Prüfziffern ("10110164Z973").
            re(r"(?<!\w)\d{2}(?:0[1-9]|[12]\d|3[01])(?:0[1-9]|1[0-2])\d{2}[A-Z]\d{3}(?!\w)"),
            // Maskierte IBAN ("DE56***************2168").
            re(r"(?<!\w)[A-Z]{2}\d{2}[ ]?[*•xX]{4,}(?:[ ]?[*•xX0-9]){0,20}?\d{2,4}(?!\w)"),
            // Postleitzahl und Ort am Zeilenanfang oder nach einem Komma, etwa "10115 Berlin".
            re(concat!(
                r"(?-i:(?:(?<=\n)|(?<=^)|(?<=, )|(?<=,)|(?<=: ))[ \t]*(?:D-)?(?!00)\d{5}[ \t]+(?!(?:Euro|EUR|Stück|Stk|Mitarbeiter|Personen|Teilnehmer|Tage|Jahre|Seiten|Meter|Kilometer|Gramm|Prozent|Einwohner|Zeichen|Wörter|Mal|Cent)\b)",
                r"[A-ZÄÖÜÀ-ÖØ-Þ][a-zà-öø-ÿ][A-Za-zÀ-ÖØ-öø-ÿ.-]+(?:[ \t]+(?:am|an der|im|ob der|in)[ \t]+[A-ZÄÖÜÀ-ÖØ-Þ][A-Za-zÀ-ÖØ-öø-ÿ.-]+|[ \t]+[A-ZÄÖÜÀ-ÖØ-Þ][a-zà-öø-ÿ][A-Za-zÀ-ÖØ-öø-ÿ.-]+)?)"
            )),
            // North American phone numbers: "(415) 555-0132", "415-555-0132", "+1 415 555 0132".
            re(r"(?<![\w-])(?:\+1[ .-]?)?(?:\(\d{3}\)[ ]?|\d{3}[ .-])\d{3}[ .-]\d{4}(?![\w-])"),
            // English dates with month names: "14 March 1985", "March 14, 1985".
            re(concat!(
                r"(?-i:(?<![\w])(?:\d{1,2}(?:st|nd|rd|th)?[ \t]+(?:January|February|March|April|May|June|July|August|September|October|November|December|Sept?)\.?,?[ \t]+(?:19|20)\d{2}|",
                r"(?:January|February|March|April|May|June|July|August|September|October|November|December|Sept?)\.?[ \t]+\d{1,2}(?:st|nd|rd|th)?,?[ \t]+(?:19|20)\d{2})(?!\d))"
            )),
            // US Social Security number ("123-45-6789").
            re(r"(?<![\w-])(?!000|666|9\d\d)\d{3}-(?!00)\d{2}-(?!0000)\d{4}(?![\w-])"),
            // UK National Insurance number ("QQ 12 34 56 C").
            re(r"(?<!\w)(?!BG|GB|NK|KN|TN|NT|ZZ)[A-CEGHJ-PR-TW-Z][A-CEGHJ-NPR-TW-Z][ ]?\d{2}[ ]?\d{2}[ ]?\d{2}[ ]?[A-D](?!\w)"),
            // Street address with number, street word and optional town and postcode (UK, US): "22 Baker Street, London NW1 6XE".
            re(&format!(
                r"(?-i:(?<![\w-])\d{{1,5}}[A-Za-z]?[ \t]+(?:\p{{Lu}}[\p{{L}}'.-]*[ \t]+){{0,3}}(?:{street_word})\b\.?(?:,?[ \t]+\p{{Lu}}[\p{{L}}.'-]+(?:[ \t]+\p{{Lu}}[\p{{L}}.'-]+)?(?:,[ \t]*[A-Z]{{2}})?[ \t]+(?:{uk_post}|\d{{5}}(?:-\d{{4}})?)|,?[ \t]+(?:{uk_post}))?)",
                street_word = EN_STREET_WORDS,
                uk_post = UK_POSTCODE
            )),
            // Number, one street word, comma, town and postcode ("3 Kingsway, Manchester M1 4BT").
            re(&format!(
                r"(?-i:(?<![\w-])\d{{1,5}}[A-Za-z]?[ \t]+\p{{Lu}}[\p{{L}}'.-]+,[ \t]*(?:\p{{Lu}}[\p{{L}}.'-]+[ \t]+){{1,2}}(?:{uk_post}))",
                uk_post = UK_POSTCODE
            )),
        ]
    })
}

const EN_STREET_WORDS: &str = r"Street|St|Road|Rd|Lane|Ln|Avenue|Ave|Close|Way|Gardens|Drive|Dr|Court|Ct|Boulevard|Blvd|Place|Pl|Crescent|Terrace|Square|Hill|Grove|Row|Park|Parkway|Highway|Hwy|Circle|Mews|Walk|Rise";
const UK_POSTCODE: &str = r"[A-Z]{1,2}\d[A-Z\d]?[ ]?\d[A-Z]{2}";

fn id_label() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    CELL.get_or_init(|| {
        re(concat!(
            r"(?i)(?<![\w-])(?:",
            r"(?:steuer|patienten|personen|kunden|personal|mitarbeiter|mitglieds?|teilnehmer|benutzer)[ -]*id",
            r"(?:[ -]*(?:nummer|nr\.?))?|",
            r"(?:registrierungs?|registrier|reg\.?|register|identifikations|identitäts|(?:personal|kinder)?ausweis|reisepass|dokumenten?|führerschein|konto|",
            r"pass|versicherungs|versicherten|rentenversicherungs|krankenversicherten|sozialversicherungs|steuer|patienten|kunden|personal|mitarbeiter|",
            r"mitglieds?|teilnehmer|matrikel|verfahrens|vorgangs|referenz|fall)[ .-]*(?:nummer|nr\.?)|",
            r"id(?:[ -]*(?:nummer|nr\.?|number|no\.?))?|aktenzeichen|(?:ihr|unser|mein|dein)[ ]+(?:zeichen|az)|geschäftszeichen|gz\.?|az\.?|",
            r"national[ ]insurance(?:[ ]number)?|nhs(?:[ ]number)?|ssn|social[ ]security(?:[ ]number)?|driver.?s[ ]licen[cs]e(?:[ ]number)?|",
            r"(?:registration|identification|passport|document|tax[ -]+id|patient|customer|employee|",
            r"membership|reference|case)[ -]+(?:id|number|no\.?))",
            r"(?![\w-])[ \t]*(?:[:=#–—-][ \t]*|(?:lautet|ist)[ \t]+)?",
            r"(?:\n[ \t]*)?",
            r"(?P<value>(?:[A-Z]{1,8}[ \t]+)?(?=[A-Z0-9._/-]*\d)[A-Z0-9]+",
            r"(?:[./_-][A-Z0-9]+)*(?:[ \t]+(?:\d{2,}|(?-i:[A-Z])[ \t]?\d{2,})){0,5})(?![\w-])",
        ))
    })
}

/// Vehicle registration after a label ("Kennzeichen F-AB 1234", "registration AB12 CDE").
fn plate_label() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    CELL.get_or_init(|| {
        re(concat!(
            r"(?i)(?<![\w-])(?:(?:amtliche[s]?[ ])?kennzeichen|kfz(?:-kennzeichen)?|(?:licen[cs]e|number|registration)[ ]plate|registration(?:[ ]number)?|plate[ ]number|reg\.?[ ]no\.?)",
            r"(?![\w-])[ \t]*(?:[:=#–—-][ \t]*|(?:lautet|ist|is|of|der|von)[ \t]+)*",
            r"(?P<value>(?-i:[A-ZÄÖÜ]{1,3}[- ][A-Z]{1,2}[ ]?\d{1,4}[EH]?|[A-Z]{2}\d{2}[ ]?[A-Z]{3}|(?=[A-Z0-9]*\d)(?=[A-Z0-9]*[A-Z])[A-Z0-9]{5,8}))(?![\w-])",
        ))
    })
}

/// Beginn einer Anschriftzeile (Straße mit Hausnummer oder Postfach), für Namen in der Zeile darüber.
const STREET_START: &str = r"(?:(?:\p{Lu}[\p{L}.'-]*[ \t]+){0,2}(?:\p{Lu}[\p{L}-]*(?:stra(?:ß|ss)e|str\.|weg|allee|platz|gasse|ring|damm|ufer|chaussee|steig|stieg|pfad|hof|markt)|Stra(?:ß|ss)e|Str\.)|(?:Am|An der|An den|Auf dem|Auf der|Im|In der|Zum|Zur|Über den|Unter den)[ \t]+\p{Lu}[\p{L}-]+)[ \t]+\d";

const NAME_TOKEN: &str = r"[A-ZÄÖÜÀ-ÖØ-Þ][A-Za-zÀ-ÖØ-öø-ÿ'’-]+";

/// Personennamen nach Beschriftungen ("Name:", "Patient:") und nach Anreden ("Frau Dr. Müller").
fn name_rules() -> &'static [Regex] {
    static CELL: OnceLock<Vec<Regex>> = OnceLock::new();
    CELL.get_or_init(|| {
        let title = r"(?:(?:Dr|Prof|Dipl|Ing|med|jur|rer|nat)\.[ \t]*)*";
        let name = format!(r"{NAME_TOKEN}(?:[ \t]+(?:(?:von|van|de|der|den|zu|zur|du|di|el|al|bin|ibn)[ \t]+)*{NAME_TOKEN}){{0,3}}");
        vec![
            re(&format!(
                concat!(
                    r"(?i:(?<![\w-])(?:vor|nach|familien|zu)?name|patient(?:in)?|antragsteller(?:/in|in)?|mieter(?:/in|in)?|vermieter(?:/in|in)?|",
                    r"kunde|kundin|(?:rechnungs|liefer)?empfänger(?:/in|in)?|absender(?:/in|in)?|ansprechpartner(?:/in|in)?|kontaktperson|versicherungsnehmer(?:/in|in)?|",
                    r"vertreten[ ]durch|geschäftsführer(?:/in|in)?|inhaber(?:/in|in)?|arbeitnehmer(?:/in|in)?|ehepartner(?:/in|in)?|unterzeichner(?:/in|in)?|",
                    r"(?:full|first|last|given|family)[ ]name|surname|applicant|tenant|landlord|recipient|sender|customer|client|employee|insured|witness|contact[ ]person|account[ ]holder)",
                    r"(?![\w-])[ \t]*:[ \t]*(?:\n[ \t]*)?(?P<value>(?-i:(?:(?:Herrn?|Frau)[ \t]+)?{title}{name}))"
                ),
                title = title,
                name = name
            )),
            re(&format!(r"(?-i:(?<![\w-])(?:Herrn?|Frau)[ \t]+(?P<value>{title}{name}))", title = title, name = name)),
            // Rolle in Klammern hinter dem Namen: "Käthe Köhler (Mieter)".
            re(&format!(
                r"(?-i:(?<![\w-])(?P<value>{name})[ \t]*\((?i:mieter|vermieter|käufer|verkäufer|patient|kunde|auftraggeber|auftragnehmer|antragsteller|versicherungsnehmer|arbeitnehmer|arbeitgeber)(?:/?in)?\))",
                name = name
            )),
            // Eigene Zeile nur mit einem Namen, darunter folgt die Anschrift (Briefkopf, Empfängerfeld).
            re(&format!(r"(?-i:^[ \t]*(?P<value>{name})[ \t]*\n[ \t]*{street})", name = name, street = STREET_START)),
            // English titles: "Dear Ms Kowalczyk", "Mr Brennan".
            re(&format!(r"(?-i:(?<![\w-])(?<!Herr )(?<!Herrn )(?<!Frau )(?:Mr|Mrs|Ms|Miss|Mx|Dr|Prof)\.?[ \t]+(?P<value>{name}))", name = name)),
            // Signature: the line after a closing phrase ("Mit freundlichen Grüßen" or "Kind regards").
            re(&format!(
                r"(?i:^[ \t]*(?:mit[ ]freundlichen[ ]grüßen|freundliche[ ]grüße|viele[ ]grüße|beste[ ]grüße|herzliche[ ]grüße|kind[ ]regards|best[ ]regards|warm[ ]regards|best[ ]wishes|yours[ ](?:sincerely|faithfully)|sincerely|regards|cheers)[ \t,!]*\n[ \t]*)(?P<value>(?-i:{name}(?:[ \t]+\p{{Lu}}\.)?(?:[ \t]+{name})?))[ \t]*$",
                name = name
            )),
        ]
    })
}

/// Zeile, die nur aus zwei bis vier Namenswörtern besteht.
fn own_line_name() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    CELL.get_or_init(|| re(&format!(r"(?-i:^[ \t]*{NAME_TOKEN}(?:[ \t]+(?:(?:von|van|de|der|den|zu|zur)[ \t]+)*{NAME_TOKEN}){{1,3}}[ \t]*$)")))
}

/// Text mit Byte-Offsets je Segment, damit Treffer Seitenbereichen zugeordnet werden können.
pub struct Indexed {
    pub text: String,
    /// (Start, Ende, Rechteck, Zeile, Segmenttext)
    pub positions: Vec<(usize, usize, Rect, usize)>,
}

pub fn indexed_text(lines: &Lines) -> Indexed {
    let mut text = String::new();
    let mut positions = Vec::new();
    for (row_index, row) in lines.iter().enumerate() {
        for (i, seg) in row.iter().enumerate() {
            if i > 0 {
                text.push(' ');
            }
            let start = text.len();
            text.push_str(&seg.text);
            positions.push((start, text.len(), seg.rect, row_index));
        }
        text.push('\n');
    }
    Indexed { text, positions }
}

/// Teilt Text in überlappende Stücke (Maße in Zeichen) für das Sprachmodell.
pub fn model_chunks(text: &str, size: usize, overlap: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let mut end = (start + size).min(chars.len());
        if end < chars.len() {
            let from = start + size / 2;
            let split = (from..end).rev().find(|&i| chars[i] == '\n').or_else(|| (from..end).rev().find(|&i| chars[i] == ' '));
            if let Some(i) = split {
                end = i + 1;
            }
        }
        out.push(chars[start..end].iter().collect());
        if end == chars.len() {
            break;
        }
        start = end - overlap;
    }
    out
}

pub fn exact_pattern(term: &str) -> Option<Regex> {
    let words: Vec<String> = term.split_whitespace().map(fancy_regex::escape).map(|c| c.into_owned()).collect();
    if words.is_empty() {
        return None;
    }
    Regex::new(&format!("(?i){}", words.join(r"\s+"))).ok()
}

/// Gefundene Stelle (eine Zeile) mit Art und gemeinsamem Schlüssel.
#[derive(Clone, Debug)]
pub struct Hit {
    pub rect: Rect,
    pub text: String,
    pub kind: Kind,
    pub key: String,
}

pub struct Found {
    pub hits: Vec<Hit>,
    /// Modellfunde, die sich im Text nicht lokalisieren ließen.
    pub unmatched: usize,
    /// Textblöcke, die ans Sprachmodell gingen, und davon endgültig gescheiterte.
    pub model_blocks: usize,
    pub model_failed: usize,
    /// Letzte Fehlermeldung des Sprachmodells (für die Anzeige, wenn nichts ging).
    pub model_error: Option<String>,
}

fn phone_label() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    CELL.get_or_init(|| re(r"(?i)(?:tel(?:efon)?|fon|mobil(?:funk)?|handy|fax|phone|mobile|rufnummer|hotline|durchwahl|erreichbar|anrufen|call|reach(?:ed)?|contact|rückruf|erreichen|unter[ ]der[ ]nummer|(?:on|under)[ ](?:the[ ])?number)\b[^\n]{0,25}$"))
}

fn other_label() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    CELL.get_or_init(|| {
        re(concat!(
            r"(?i)(?:rechnung|rechnungs|invoice|beleg|kunden|kund|kd|referenz|ref|bestell|order|auftrag|vertrag|zähler|zaehler|ident|",
            r"transaktion|vorgang|ticket|abrechnung|zahlung|buchung|lieferschein|sendungs|tracking|paket|konto|mandat|gläubiger|",
            r"personal|mitarbeiter|pers|steuer|versicherungs|sozialversicherungs|aktenzeichen|az|id|nr|nummer|number|no|#)[ .\-:#]*$"
        ))
    })
}

/// Datum mit zweistelligem Jahr zählt nur hinter einer Geburts-Beschriftung (Tabellenkopf bis etwa 250 Zeichen davor).
fn plausible_dob(text: &str, lo: usize) -> bool {
    static CELL: OnceLock<Regex> = OnceLock::new();
    let label = CELL.get_or_init(|| re(r"(?i)geb(?:urts)?[ .\-]*(?:dat|tag|datum)?\b|geboren"));
    let from = (lo.saturating_sub(250)..=lo).find(|&i| text.is_char_boundary(i)).unwrap_or(lo);
    label.is_match(&text[from..lo]).unwrap_or(false)
}

/// Bei Telefonmustern: Treffer in Links, hinter Rechnungs-/Kunden-/Referenznummer-Beschriftungen und
/// reine Ziffernfolgen ohne Telefonkontext sind keine Rufnummern.
fn plausible_phone(text: &str, lo: usize, hi: usize) -> bool {
    let value = &text[lo..hi];
    let line_start = text[..lo].rfind('\n').map(|i| i + 1).unwrap_or(0);
    // Vorheriges Wort aus der Zeile davor mitnehmen, falls die Beschriftung über dem Wert steht.
    let ctx_start = text[..line_start.saturating_sub(1)].rfind('\n').map(|i| i + 1).unwrap_or(0).max(lo.saturating_sub(120));
    let ctx_start = (ctx_start..=lo).find(|&i| text.is_char_boundary(i)).unwrap_or(lo);
    let before = &text[ctx_start..lo];
    // Teil eines Links oder Dateipfads: das Token (bis Leerzeichen) um den Treffer herum.
    let token_start = text[..lo].rfind(|c: char| c.is_whitespace()).map(|i| i + 1).unwrap_or(0);
    let token_end = text[hi..].find(|c: char| c.is_whitespace()).map(|i| hi + i).unwrap_or(text.len());
    let token = &text[token_start..token_end];
    let lower = token.to_lowercase();
    if lower.contains("://") || lower.starts_with("www.") || lower.contains("www.") || lower.starts_with("mailto:") {
        return false;
    }
    if text[token_start..lo].contains(['/', '=', '?', '&', '#', '_']) && !value.starts_with(['+', '(']) && !phone_label().is_match(before.trim_end()).unwrap_or(false) {
        return false;
    }
    let before_line = before.rsplit('\n').next().unwrap_or("");
    if phone_label().is_match(before_line).unwrap_or(false) || phone_label().is_match(before.trim_end()).unwrap_or(false) {
        return true;
    }
    // Hängt der Wert an Buchstaben oder Unterstrich an ("R-0123456789", "INV_0123456"), ist es eine Kennung.
    // Mitten in einer Zifferngruppe mit Bindestrich ("1002-02-000629"): Teil einer längeren Nummer.
    if text[..lo].ends_with(|c: char| c == '-' || c == '/') && text[..lo - 1].ends_with(|d: char| d.is_ascii_digit()) {
        return false;
    }
    if text[..lo].chars().next_back().is_some_and(|c| c == '_' || c == '-' && text[..lo - 1].chars().next_back().is_some_and(|d| d.is_alphabetic())) {
        return false;
    }
    if other_label().is_match(before.trim_end()).unwrap_or(false) {
        return false;
    }
    let digits: String = value.chars().filter(char::is_ascii_digit).collect();
    let has_sep = value.chars().any(|c| matches!(c, ' ' | '(' | ')' | '/' | '-'));
    if value.starts_with('+') || (value.starts_with("00") && !value.starts_with("000") && has_sep) {
        return true;
    }
    // Ohne Trenner und ohne Telefonwort nur Mobilfunknummern (015x, 016x, 017x mit 10 bis 11 Ziffern).
    if !has_sep {
        return (digits.starts_with("015") || digits.starts_with("016") || digits.starts_with("017")) && (10..=11).contains(&digits.len());
    }
    if value.starts_with('(') {
        return digits.len() >= 10;
    }
    // Mit Trennern: Vorwahl-Ziffernblock (3 bis 6 Ziffern) muss vorn stehen, keine Datums-/Zahlenreihe.
    let area = value.split(|c: char| !c.is_ascii_digit()).next().unwrap_or("").len();
    !value.contains(['.', ',']) && (3..=6).contains(&area) && !value.starts_with("000")
}

pub fn find_hits(
    lines: &Lines,
    detector: &mut dyn FnMut(&str) -> Result<Vec<Finding>>,
    extra: &[String],
    cancel: &Cancel,
) -> Result<Found> {
    let index = indexed_text(lines);
    let text = &index.text;
    // Regeln stehen vor Modellfunden: bei Überschneidung zählt die erste Art.
    let mut spans: Vec<(usize, usize, Kind)> = Vec::new();
    let kinds = [Kind::Email, Kind::Bank, Kind::Telefon, Kind::Datum, Kind::Datum, Kind::Bank, Kind::Adresse, Kind::Datum, Kind::Nummer, Kind::Bank, Kind::Adresse, Kind::Telefon, Kind::Datum, Kind::Nummer, Kind::Nummer, Kind::Adresse, Kind::Adresse];
    for (i, (p, kind)) in patterns().iter().zip(kinds).enumerate() {
        let two_digit_year = i == 7;
        if i < LINE_PATTERNS_FROM {
            spans.extend(p.find_iter(text).flatten().map(|m| (m.start(), m.end(), kind)));
        } else {
            // Anschriften stehen innerhalb einer Zeile. Zeilenweise suchen hält die Laufzeit linear
            // (auf Text über etwa 64 KB bricht die Regex-Engine mit Unicode-Klassen sonst stark ein).
            let mut offset = 0;
            let mut rows = text.split('\n').peekable();
            while let Some(line) = rows.next() {
                if line.len() <= 4000 {
                    // A value that wraps onto the next line (IBAN, phone number, address) is matched on the line
                    // plus a short prefix of the next one; only matches that start in this line count.
                    let wraps = matches!(i, 1..=5 | 11..=16);
                    let hay = match rows.peek() {
                        Some(next) if wraps && !next.is_empty() => {
                            let cut = (0..=next.len().min(48)).rev().find(|&i| next.is_char_boundary(i)).unwrap_or(0);
                            format!("{line} {}", &next[..cut])
                        }
                        _ => line.to_string(),
                    };
                    spans.extend(
                        p.find_iter(&hay)
                            .flatten()
                            .filter(|m| m.start() < line.len())
                            .map(|m| (offset + m.start(), offset + m.end(), kind))
                            .filter(|&(lo, hi, k)| match k {
                                Kind::Telefon => plausible_phone(text, lo, hi),
                                _ if two_digit_year => plausible_dob(text, lo),
                                _ => true,
                            }),
                    );
                }
                offset += line.len() + 1;
            }
        }
    }
    // Blockweise (höchstens etwa 16 KB, an Zeilenenden getrennt), damit lange Texte linear bleiben.
    let mut offset = 0;
    while offset < text.len() {
        let mut end = (offset + 16_000).min(text.len());
        if end < text.len() {
            end = text[offset..end].rfind('\n').map(|i| offset + i + 1).unwrap_or_else(|| (end..text.len()).find(|&i| text.is_char_boundary(i)).unwrap_or(text.len()));
        }
        let block = &text[offset..end];
        spans.extend(plate_label().captures_iter(block).flatten().filter_map(|c| c.name("value")).map(|m| (offset + m.start(), offset + m.end(), Kind::Nummer)));
        spans.extend(id_label().captures_iter(block).flatten().filter_map(|c| c.name("value")).map(|m| (offset + m.start(), offset + m.end(), Kind::Nummer)));
        offset = end;
    }
    // Namensregeln zeilenweise: Sie arbeiten ohnehin nur innerhalb einer Zeile, und die Zeilenlänge
    // bleibt begrenzt (bei sehr langen Zeilen wird die Regex-Engine mit Unicode-Klassen sehr langsam).
    // Jeweils eine Zeile samt der folgenden (Name über der Anschrift, Wert nach "Name:" in der nächsten Zeile).
    let mut offset = 0;
    let mut rows = text.split('\n').peekable();
    while let Some(line) = rows.next() {
        if line.len() <= 4000 {
            // Nur Beschriftung am Zeilenende und kurze Namenszeilen brauchen die Folgezeile.
            let next = rows.peek().copied().filter(|n| n.len() <= 4000);
            let pair = |join: bool| match next {
                Some(n) if join => format!("{line}\n{n}"),
                _ => line.to_string(),
            };
            for (i, p) in name_rules().iter().enumerate() {
                let join = match i {
                    0 => line.trim_end().ends_with(':'),
                    3 => line.len() <= 80 && !line.contains(|c: char| c.is_ascii_digit()),
                    5 => line.len() <= 60,
                    _ => false,
                };
                spans.extend(
                    p.captures_iter(&pair(join))
                        .flatten()
                        .filter_map(|c| c.name("value"))
                        .filter(|m| !crate::llm::looks_like_organisation(m.as_str()))
                        .map(|m| (offset + m.start(), offset + m.end(), Kind::Person)),
                );
            }
        }
        offset += line.len() + 1;
    }
    for term in extra {
        if let Some(p) = exact_pattern(term) {
            spans.extend(p.find_iter(text).flatten().map(|m| (m.start(), m.end(), Kind::Begriff)));
        }
    }
    let mut missed: HashSet<String> = HashSet::new();
    let (mut model_blocks, mut model_failed, mut model_error) = (0usize, 0usize, None::<String>);
    if !text.trim().is_empty() {
        // Zahlenlastige Seiten (Tabellen, Abrechnungen) brauchen viel mehr Token je Zeichen: kleinere Blöcke.
        let trimmed = text.trim();
        let digits = trimmed.chars().filter(char::is_ascii_digit).count();
        let (size, overlap) = if digits * 100 > trimmed.chars().count() * 22 { (800, 100) } else { (1650, 220) };
        for chunk in model_chunks(trimmed, size, overlap) {
            cancel.check()?;
            model_blocks += 1;
            // Scheitert ein Block auch nach den Wiederholungen, bleiben für ihn die festen Regeln.
            let findings = match detector(&chunk) {
                Ok(f) => f,
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(e) => {
                    model_failed += 1;
                    model_error = Some(e.to_string());
                    continue;
                }
            };
            for finding in findings {
                let term = finding.text.trim().to_string();
                let Some(p) = exact_pattern(&term) else { continue };
                let hits: Vec<_> = p.find_iter(text).flatten().collect();
                if hits.is_empty() {
                    missed.insert(term);
                }
                for m in &hits {
                    let (mut lo, mut hi) = (m.start(), m.end());
                    // Das Modell liefert oft nur den Vornamen: steht der Fund allein in einer Zeile mit
                    // weiteren Namenswörtern ("Zilly Zahnfee"), gilt die ganze Zeile als Name.
                    if finding.kind == Kind::Person {
                        let line_lo = text[..lo].rfind('\n').map_or(0, |i| i + 1);
                        let line_hi = text[hi..].find('\n').map_or(text.len(), |i| hi + i);
                        let line = &text[line_lo..line_hi];
                        if line.len() <= 80 && own_line_name().is_match(line).unwrap_or(false) {
                            lo = line_lo + (line.len() - line.trim_start().len());
                            hi = line_hi - (line.len() - line.trim_end().len());
                        }
                    }
                    spans.push((lo, hi, finding.kind));
                }
            }
        }
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (lo, hi, kind) in spans {
        // Positionen sind nach Start sortiert: erst per Binärsuche zum ersten möglichen Segment springen.
        let first = index.positions.partition_point(|p| p.1 <= lo);
        let covered: Vec<_> = index.positions[first..].iter().take_while(|(s, _, _, _)| *s < hi).collect();
        let matched = text[lo..hi].split_whitespace().collect::<Vec<_>>().join(" ");
        let key = normalize(&matched);
        let mut row_ids: Vec<usize> = covered.iter().map(|c| c.3).collect();
        row_ids.dedup();
        for row in row_ids {
            let mut rects = covered.iter().filter(|c| c.3 == row).map(|c| c.2);
            let Some(first) = rects.next() else { continue };
            let rect = rects.fold(first, |a, r| a.union(r));
            if seen.insert(rect.key()) {
                out.push(Hit { rect, text: matched.clone(), kind, key: key.clone() });
            }
        }
    }
    Ok(Found { hits: out, unmatched: missed.len(), model_blocks, model_failed, model_error })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Segment;

    #[test]
    fn all_fixed_patterns_compile() {
        assert!(patterns().len() >= 8);
    }

    fn line(words: &[&str]) -> Vec<Segment> {
        words
            .iter()
            .enumerate()
            .map(|(i, w)| Segment { text: w.to_string(), rect: Rect { left: i as f32 * 50.0, top: 0.0, right: i as f32 * 50.0 + 40.0, bottom: 10.0 } })
            .collect()
    }
    fn found(words: &[&str], extra: &[String]) -> Vec<Hit> {
        let lines = vec![line(words)];
        find_hits(&lines, &mut |_| Ok(vec![]), extra, &Cancel::default()).unwrap().hits
    }
    fn masked(words: &[&str], extra: &[String]) -> Vec<Rect> {
        found(words, extra).into_iter().map(|h| h.rect).collect()
    }

    #[test]
    fn finds_email_phone_date() {
        assert_eq!(masked(&["Mail", "max@beispiel.de"], &[]).len(), 1);
        assert_eq!(masked(&["Tel", "0341 1234567"], &[]).len(), 1);
        assert_eq!(masked(&["geboren", "12.03.1984"], &[]).len(), 1);
        assert!(masked(&["Nichts", "Vertrauliches"], &[]).is_empty());
    }

    #[test]
    fn id_labels_catch_the_value_only() {
        let rects = masked(&["ID-Nr.", "AB-55019"], &[]);
        assert_eq!(rects.len(), 1);
        assert_eq!(rects[0].left, 50.0);
        assert_eq!(masked(&["Reg.-Nr.", "DE-38452"], &[]).len(), 1);
        // Mehrteiliger Wert: eine Stelle über beide Wörter.
        let r = masked(&["Registrierungsnummer:", "HRB", "120889"], &[]);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].left, r[0].right), (50.0, 140.0));
    }

    #[test]
    fn extra_terms_match_across_segments() {
        let extra = vec!["Maria Mustermann".to_string()];
        let r = masked(&["Frau", "Maria", "Mustermann"], &extra);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].left, r[0].right), (50.0, 140.0));
    }

    #[test]
    fn model_terms_are_located_or_counted_as_unmatched() {
        let lines = vec![line(&["Herr", "Schulze", "kam"])];
        let f = |text: &str| Finding { text: text.into(), kind: Kind::Person };
        let m = find_hits(&lines, &mut |_| Ok(vec![f("Schulze"), f("Erfunden")]), &[], &Cancel::default()).unwrap();
        assert_eq!((m.hits.len(), m.unmatched), (1, 1));
        assert_eq!((m.hits[0].kind, m.hits[0].key.as_str()), (Kind::Person, "schulze"));
    }

    #[test]
    fn chunks_overlap_and_cover_everything() {
        let text = "wort ".repeat(1000);
        let chunks = model_chunks(&text, 1650, 220);
        assert!(chunks.len() > 2);
        assert!(chunks.iter().all(|c| c.chars().count() <= 1650));
        assert!(chunks.last().unwrap().ends_with("wort "));
    }

    #[test]
    fn german_addresses_and_postcodes() {
        assert_eq!(masked(&["Königsberger", "Straße", "112a"], &[]).len(), 1);
        assert_eq!(masked(&["Karl-Liebknecht-Straße", "3"], &[]).len(), 1);
        assert_eq!(masked(&["Am", "Mühlenweg", "42"], &[]).len(), 1);
        assert_eq!(masked(&["Wohnort:", "10115", "Berlin"], &[]).len(), 1);
        assert!(masked(&["20000", "Stück", "bestellt"], &[]).is_empty());
        assert!(masked(&["Summe", "12345", "Euro"], &[]).is_empty());
    }

    #[test]
    fn names_after_labels_and_salutations() {
        assert_eq!(masked(&["Patient:", "Hans-Peter", "Größmann", "(geb."], &[]).len(), 1);
        assert_eq!(masked(&["Sehr", "geehrte", "Frau", "Dr.", "Köhler,"], &[]).len(), 1);
        assert!(masked(&["Herr", "der", "Ringe"], &[]).is_empty());
        assert!(masked(&["der", "Kunde", "kam", "später"], &[]).is_empty());
    }

    #[test]
    fn names_in_address_blocks_roles_and_next_line() {
        let rows = |texts: &[&[&str]]| -> Vec<Hit> {
            let lines: Lines = texts
                .iter()
                .enumerate()
                .map(|(r, w)| {
                    let mut l = line(w);
                    l.iter_mut().for_each(|s| {
                        s.rect.top += r as f32 * 20.0;
                        s.rect.bottom += r as f32 * 20.0;
                    });
                    l
                })
                .collect();
            find_hits(&lines, &mut |_| Ok(vec![]), &[], &Cancel::default()).unwrap().hits
        };
        // Name über der Anschrift.
        let hits = rows(&[&["Hülya", "Schmidt"], &["Gartenstieg", "119"], &["04109", "Leipzig"]]);
        assert!(hits.iter().any(|h| h.kind == Kind::Person && h.text == "Hülya Schmidt"));
        let hits = rows(&[&["Fatma", "von", "der", "Heide"], &["Königsberger", "Straße", "35"]]);
        assert!(hits.iter().any(|h| h.kind == Kind::Person && h.text == "Fatma von der Heide"), "{:?}", hits.iter().map(|h| (h.text.clone(), h.kind)).collect::<Vec<_>>());
        // Ohne Anschrift darunter bleibt eine Überschrift unberührt.
        assert!(!rows(&[&["Stadtwerke", "Beispielstadt"], &["Rechnung", "2022"]]).iter().any(|h| h.kind == Kind::Person));
        // Rolle in Klammern und Wert in der Zeile nach der Beschriftung.
        assert!(found(&["und", "Käthe", "Köhler", "(Mieter),"], &[]).iter().any(|h| h.text == "Käthe Köhler"));
        let hits = rows(&[&["Rechnungsempfänger:"], &["Sören", "Lehmann"]]);
        assert!(hits.iter().any(|h| h.kind == Kind::Person && h.text == "Sören Lehmann"));
    }

    #[test]
    fn model_first_name_grows_to_the_whole_name_line() {
        let lines: Lines = vec![line(&["Zilly", "Zahnfee"]), line(&["Kerstin", "15.03.12", "J"])];
        let mut ask = |_: &str| Ok(vec![Finding { text: "Zilly".into(), kind: Kind::Person }, Finding { text: "Kerstin".into(), kind: Kind::Person }]);
        let hits = find_hits(&lines, &mut ask, &[], &Cancel::default()).unwrap().hits;
        assert!(hits.iter().any(|h| h.text == "Zilly Zahnfee"));
        assert!(hits.iter().any(|h| h.text == "Kerstin") && !hits.iter().any(|h| h.text.starts_with("Kerstin 15")));
    }

    #[test]
    fn more_id_labels_and_values() {
        assert_eq!(masked(&["Personalausweisnummer:", "L44Z86L7"], &[]).len(), 1);
        assert_eq!(masked(&["Versicherungsnummer:", "60", "462299", "B", "504"], &[]).len(), 1);
        assert_eq!(masked(&["Ihr", "Zeichen:", "VG", "85/19-7272"], &[]).len(), 1);
        assert_eq!(masked(&["Karte", "4111 1111 1111 1111"], &[]).len(), 1);
        assert_eq!(masked(&["geboren", "am", "12.", "März", "1984"], &[]).len(), 1);
    }

    #[test]
    fn huge_text_stays_fast() {
        // 60 000 Wörter in 5 000 Zeilen, mit Straßen, Nummern und Großbuchstaben.
        let lines: Vec<Vec<Segment>> = (0..5_000)
            .map(|r| {
                (0..12)
                    .map(|i| {
                        let w = if i % 7 == 0 { "1234567" } else if i % 5 == 0 { "ID" } else { "Müller-Straße" };
                        Segment { text: w.into(), rect: Rect { left: i as f32, top: r as f32, right: i as f32 + 0.5, bottom: r as f32 + 1.0 } }
                    })
                    .collect()
            })
            .collect();
        let start = std::time::Instant::now();
        let _ = find_hits(&lines, &mut |_| Ok(vec![]), &[], &Cancel::default()).unwrap();
        // Der Fehler, den der Test verhindern soll, brauchte Minuten. Im Debug-Build auf dem CI-Rechner dauert der Lauf
        // bereits 25 bis 31 s, eine Grenze von 30 s war daher unzuverlässig.
        assert!(start.elapsed().as_secs() < 90, "Regeln zu langsam: {:?}", start.elapsed());
    }

    #[test]
    fn cancellation_stops_detection() {
        let cancel = Cancel::default();
        cancel.cancel();
        let lines = vec![line(&["Text"])];
        assert!(find_hits(&lines, &mut |_| Ok(vec![]), &[], &cancel).is_err());
    }

    #[test]
    fn kinds_and_shared_keys_for_pseudonyms() {
        let hits = found(&["Mail", "max@beispiel.de", "ID-Nr.", "AB-55019"], &[]);
        assert!(hits.iter().any(|h| h.kind == Kind::Email));
        assert!(hits.iter().any(|h| h.kind == Kind::Nummer && h.key == "ab55019"));
        // Gleicher Name über zwei Zeilen: je Zeile eine Stelle, gleicher Schlüssel.
        let mut second = line(&["Mustermann"]);
        second[0].rect.top = 20.0;
        second[0].rect.bottom = 30.0;
        let lines = vec![line(&["Maria"]), second];
        let extra = vec!["Maria Mustermann".to_string()];
        let h = find_hits(&lines, &mut |_| Ok(vec![]), &extra, &Cancel::default()).unwrap().hits;
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].key, h[1].key);
    }

    /// Baut aus Textzeilen Segmente je Wort (wie die Textebene einer PDF).
    fn page(text: &str) -> Lines {
        text.lines()
            .enumerate()
            .map(|(r, l)| {
                l.split_whitespace()
                    .enumerate()
                    .map(|(i, w)| Segment { text: w.into(), rect: Rect { left: i as f32 * 50.0, top: r as f32 * 12.0, right: i as f32 * 50.0 + 40.0, bottom: r as f32 * 12.0 + 10.0 } })
                    .collect()
            })
            .collect()
    }
    fn rule_hits(text: &str) -> Vec<String> {
        find_hits(&page(text), &mut |_| Ok(vec![]), &[], &Cancel::default()).unwrap().hits.into_iter().map(|h| h.text).collect()
    }
    fn phones(text: &str) -> Vec<String> {
        find_hits(&page(text), &mut |_| Ok(vec![]), &[], &Cancel::default()).unwrap().hits.into_iter().filter(|h| h.kind == Kind::Telefon).map(|h| h.text).collect()
    }

    #[test]
    fn real_phone_numbers_still_found() {
        assert_eq!(phones("Tel: 0511/925-2887"), vec!["0511/925-2887"]);
        assert_eq!(phones("Telefon 030 1234567"), vec!["030 1234567"]);
        assert_eq!(phones("Erreichbar unter +49 170 1234567"), vec!["+49 170 1234567"]);
        assert_eq!(phones("Mobil: 01701234567"), vec!["01701234567"]);
        assert_eq!(phones("01761234567"), vec!["01761234567"]);
        assert_eq!(phones("Fax: 0511 9252888"), vec!["0511 9252888"]);
        assert_eq!(phones("Hotline 0800 1234567"), vec!["0800 1234567"]);
        assert_eq!(phones("Rufen Sie an: (0351) 123456").len(), 1);
    }

    #[test]
    fn invoice_numbers_and_links_are_no_phone_numbers() {
        // Synthetisch nachgebaut nach Hetzner-, Telekom- und Stromrechnungen.
        let hetzner = "Hetzner Online GmbH\nRechnungsnummer: 087000123456\nKundennummer: K0123456789\n\
            Rechnung online abrufen: https://accounts.hetzner.com/invoice/087000123456\n\
            Link: https://accounts.hetzner.com/invoice/0870001234567/download\nBestellnummer 0123456789 vom Auftrag\n\
            Referenz 0049123456789 Zahlung\nRechnungsnr.\n087000123456\nUSt-IdNr. DE812871812\nServer #0123456789 Standort FSN1";
        assert!(phones(hetzner).is_empty(), "{:?}", phones(hetzner));
        let telekom = "Telekom Deutschland GmbH\nRechnung 0321456789012 vom 05.11.2025\nKundennummer 0123456789\nBeleg-Nr. 0210045678\n\
            Rechnungsnummer 0321 4567 8901 2\nOnline-Rechnung: www.telekom.de/rechnung/0321456789012\nBuchungskonto 0123456789\n\
            Vertragsnummer: 0345123456\nAbrechnungszeitraum 01.10.2025 bis 31.10.2025\nBetrag 1.234.567,89 EUR";
        assert!(phones(telekom).is_empty(), "{:?}", phones(telekom));
        let strom = "Stadtwerke Beispielstadt\nZählernummer 0012345678\nZählpunkt DE0012345678901234567890123456789\n\
            Kundennummer 0123 456 789\nRechnung Nr. 0098-7654321\nVerbrauch 3.456 kWh Abschlag 0123456\nMandatsreferenz 0000123456\n\
            Download unter https://portal.stadtwerke-beispiel.de/rechnung?id=0123456789&k=0987654321";
        assert!(phones(strom).is_empty(), "{:?}", phones(strom));
        // Rechnungsnummer ohne Beschriftung in der Zeile, reine Ziffern.
        assert!(phones("R-0123456789").is_empty());
        assert!(phones("0123456789").is_empty());
        assert!(phones("INV_0123456789").is_empty());
    }

    /// Synthetischer Bezügebescheid: dichtes Monospace-Layout, zwei Spalten, Wasserzeichen-Störungen.
    const PAYROLL: &str = "Aktenzeichen\n\
Kd-Nr Abr Personal-Nr Arbeitgeber-Nr Dienstst UST Sachb\n\
1002-02-000629 6 0000000000 1 00210 13000 3425 7 1 08.25 08.25\n\
Vertrauliche Personalsache\n\
02/NLBV-Ref. 21- 30149 Hannover\n\
0002 22\n\
  Max Mustermann\n\
  Beispielreferat 13\n\
  Musterstr. 14\n\
  30449 Hannover\n\
Gehaltsmitteilung für September 2025\n\
Ansprechpartner/in (Bezüge): Tel: 0511/925-2887\n\
Postfachnummer: 44482543\n\
BIC IBAN\n\
SPKHDE2HXXX DE56***************2168\n\
Geburts-Datum Versicherungs-Nr SV Kinderfreib.\n\
V 11.01.64 10110164Z973 4 2,0\n\
Abrechnungsergebnisse lfd. Monat Vormonate Summen Monat Jahr\n\
Stpfl. Brutto 3863,97 34600,66\n\
Lohnsteuer 512,41 4568,78\n\
KV-Brutto 3980,57 35640,45\n\
JLL Grundentgelt 3358,12\n\
NNL VersAnt ZVK 32,24\n\
JLL Mitv. Wohnung 590,00\n\
Muster Muster 20020 TV-L AN 10080\n\
01.02.24 9a NIW 03\n\
Auszahlungsbetrag 1927,80\n\
*IBAN:\n\
DE57***************6827\n\
Überweisungsbetrag 1927,80\n\
KIND-NAME GEB.DAT O S F P Z S V G.-BIS\n\
Kerstin 15.03.12 J\n\
Stefan 17.07.15 J\n\
Steuer-ID 51032798549\n";

    #[test]
    fn payroll_sensitive_fields_found_and_numbers_left_alone() {
        let hits = rule_hits(PAYROLL);
        for expected in ["0511/925-2887", "DE56***************2168", "DE57***************6827", "10110164Z973", "11.01.64", "15.03.12", "17.07.15", "51032798549", "Musterstr. 14", "30449 Hannover"] {
            assert!(hits.iter().any(|h| h == expected), "{expected} fehlt in {hits:?}");
        }
        for harmless in ["3863,97", "34600,66", "1927,80", "3358,12", "20020", "10080", "01.02.24", "08.25", "00210", "44482543", "1002-02-000629", "0000000000"] {
            assert!(!hits.iter().any(|h| h.contains(harmless)), "{harmless} zu Unrecht in {hits:?}");
        }
    }

    #[test]
    fn payroll_tariff_codes_and_offices_are_no_personal_data() {
        let text = "Zilly Zahnfee\nNLBV Referat 13\nLeitstelle IuK\nAuestr. 14\n30449 Hannover\n20020 TV-L AN 10080\nTarif 20020 TV-L AN\n";
        let hits = rule_hits(text);
        for expected in ["Auestr. 14", "30449 Hannover"] {
            assert!(hits.iter().any(|h| h == expected), "{expected} fehlt in {hits:?}");
        }
        for wrong in ["Leitstelle", "20020", "TV-L"] {
            assert!(!hits.iter().any(|h| h.contains(wrong)), "{wrong} zu Unrecht in {hits:?}");
        }
    }

    #[test]
    fn dense_payroll_survives_failing_and_flaky_model() {
        let lines = page(PAYROLL);
        // Modell scheitert immer: Regeln bleiben, nichts bricht ab.
        let all_fail = find_hits(&lines, &mut |_| Err(Error::msg("Das Modell hat keine vollständige Antwort geliefert.")), &[], &Cancel::default()).unwrap();
        assert!(all_fail.model_blocks > 1);
        assert_eq!(all_fail.model_failed, all_fail.model_blocks);
        assert!(all_fail.hits.iter().any(|h| h.text == "0511/925-2887"));
        // Jeder zweite Block scheitert, der andere liefert einen Namen.
        let mut n = 0;
        let flaky = find_hits(
            &lines,
            &mut |_| {
                n += 1;
                if n % 2 == 0 { Err(Error::msg("kaputt")) } else { Ok(vec![Finding { text: "Max Mustermann".into(), kind: Kind::Person }]) }
            },
            &[],
            &Cancel::default(),
        )
        .unwrap();
        assert!(flaky.model_failed >= 1 && flaky.model_failed < flaky.model_blocks);
        assert!(flaky.hits.iter().any(|h| h.kind == Kind::Person));
        // Abbruch durch die Person bleibt ein Abbruch.
        assert!(matches!(find_hits(&lines, &mut |_| Err(Error::Cancelled), &[], &Cancel::default()), Err(Error::Cancelled)));
    }

    #[test]
    fn number_heavy_text_uses_smaller_model_blocks() {
        let dense = "3863,97 34600,66 512,41 4568,78\n".repeat(120);
        let lines = page(&dense);
        let mut sizes = vec![];
        let _ = find_hits(&lines, &mut |c| { sizes.push(c.chars().count()); Ok(vec![]) }, &[], &Cancel::default()).unwrap();
        assert!(sizes.iter().all(|&s| s <= 800), "{sizes:?}");
    }

    fn texts(rows: &[&[&str]]) -> Vec<String> {
        let lines: Vec<_> = rows.iter().enumerate().map(|(r, w)| {
            w.iter().enumerate().map(|(i, t)| Segment { text: t.to_string(), rect: Rect { left: i as f32 * 50.0, top: r as f32 * 12.0, right: i as f32 * 50.0 + 40.0, bottom: r as f32 * 12.0 + 10.0 } }).collect()
        }).collect();
        find_hits(&lines, &mut |_| Ok(vec![]), &[], &Cancel::default()).unwrap().hits.into_iter().map(|h| h.text).collect()
    }

    #[test]
    fn english_formats_are_found() {
        assert!(texts(&[&["at", "22", "Baker", "Street,", "London", "NW1", "6XE", "today"]]).contains(&"22 Baker Street, London NW1 6XE".to_string()));
        assert!(texts(&[&["3", "Kingsway,", "Manchester", "M1", "4BT"]]).iter().any(|t| t == "3 Kingsway, Manchester M1 4BT"));
        assert!(texts(&[&["1450", "Maple", "Avenue,", "Springfield,", "IL", "62704"]]).iter().any(|t| t == "1450 Maple Avenue, Springfield, IL 62704"));
        assert!(texts(&[&["born", "March", "14,", "1985"]]).iter().any(|t| t == "March 14, 1985"));
        assert!(texts(&[&["born", "14", "March", "1985"]]).iter().any(|t| t == "14 March 1985"));
        assert!(texts(&[&["SSN", "078-05-1120"]]).iter().any(|t| t == "078-05-1120"));
        assert!(texts(&[&["call", "on", "(415)", "555-0132"]]).iter().any(|t| t == "(415) 555-0132"));
        assert!(texts(&[&["NI", "number", "AB", "12", "34", "56", "C"]]).iter().any(|t| t == "AB 12 34 56 C"));
        assert!(texts(&[&["Dear", "Ms", "Kowalczyk,"]]).iter().any(|t| t == "Kowalczyk"));
        assert!(texts(&[&["Kind", "regards"], &["Hamza", "R.", "Kowalczyk"]]).iter().any(|t| t == "Hamza R. Kowalczyk"));
    }

    #[test]
    fn vehicle_registrations_need_a_label() {
        assert!(texts(&[&["Kennzeichen", "F-LV", "4962", "stand"]]).iter().any(|t| t == "F-LV 4962"));
        assert!(texts(&[&["the", "registration", "EJ58", "DYK", "was"]]).iter().any(|t| t == "EJ58 DYK"));
        assert!(texts(&[&["nach", "DIN", "EN", "1234", "und", "Raum", "B", "204"]]).is_empty());
    }

    #[test]
    fn values_that_wrap_onto_the_next_line_are_found_whole() {
        let t = texts(&[&["Konto", "DE74", "0681", "2415", "8683", "4497"], &["86", "monatlich"]]);
        assert!(t.iter().any(|x| x == "DE74 0681 2415 8683 4497 86"), "{t:?}");
        let t = texts(&[&["rufen", "Sie", "an:", "+49", "40"], &["4318092", "zurück"]]);
        assert!(t.iter().any(|x| x == "+49 40 4318092"), "{t:?}");
        // A town on the next line is not swallowed by the postcode rule.
        let t = texts(&[&["30449", "Hannover"], &["Gehaltsmitteilung"]]);
        assert!(t.iter().all(|x| !x.contains("Gehaltsmitteilung")), "{t:?}");
    }

    #[test]
    fn plain_numbers_and_codes_stay_untouched_in_english_text() {
        for words in [vec!["Item", "48-2210-B", "costs", "$19.99"], vec!["version", "2.4.1", "at", "2:30", "pm"], vec!["room", "B", "204", "section", "12(3)"], vec!["order", "600-555-0141"]] {
            assert!(texts(&[&words]).is_empty(), "{words:?}");
        }
    }
}
