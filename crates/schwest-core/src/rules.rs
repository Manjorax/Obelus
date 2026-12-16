//! Feste Muster, Textindex und Zuordnung von Fundstellen zu Seitenbereichen.
use crate::geom::{Lines, Rect};
use crate::llm::Finding;
use crate::marks::{normalize, Kind};
use crate::{Cancel, Result};
use fancy_regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("gültiges Muster")
}

fn patterns() -> &'static [Regex] {
    static CELL: OnceLock<Vec<Regex>> = OnceLock::new();
    CELL.get_or_init(|| {
        vec![
            re(r"(?i)[\w.%+\-]+[ \t]*@[ \t]*[\w.\-]+[ \t]*\.[ \t]*[a-z]{2,}\b"),
            re(r"(?<!\w)[A-Z]{2}\d{2}(?:[ ]?[A-Z0-9]){11,30}(?!\w)"),
            re(r"(?<!\w)(?:\+\d{1,3}|00\d{1,3}|0\d)(?:[ ()/\-]*\d){6,14}(?!\w)"),
            re(r"\b\d{1,2}[./-]\d{1,2}[./-](?:19|20)\d{2}\b"),
        ]
    })
}

fn id_label() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    CELL.get_or_init(|| {
        re(concat!(
            r"(?i)(?<![\w-])(?:",
            r"(?:steuer|patienten|personen|kunden|personal|mitarbeiter|mitglieds?|teilnehmer|benutzer)[ -]*id",
            r"(?:[ -]*(?:nummer|nr\.?))?|",
            r"(?:registrierungs?|registrier|reg\.?|register|identifikations|identitäts|ausweis|dokumenten?|",
            r"pass|versicherungs|sozialversicherungs|steuer|patienten|kunden|personal|mitarbeiter|",
            r"mitglieds?|teilnehmer|matrikel|verfahrens|vorgangs|referenz|fall)[ .-]*(?:nummer|nr\.?)|",
            r"id(?:[ -]*(?:nummer|nr\.?|number|no\.?))?|aktenzeichen|",
            r"(?:registration|identification|passport|document|tax[ -]+id|patient|customer|employee|",
            r"membership|reference|case)[ -]+(?:id|number|no\.?))",
            r"(?![\w-])[ \t]*(?:[:=#–—-][ \t]*|(?:lautet|ist)[ \t]+)?",
            r"(?:\n[ \t]*)?",
            r"(?P<value>(?:[A-Z]{1,8}[ \t]+)?(?=[A-Z0-9._/-]*\d)[A-Z0-9]+",
            r"(?:[./_-][A-Z0-9]+)*(?:[ \t]+\d{2,}){0,5})(?![\w-])",
        ))
    })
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
    let kinds = [Kind::Email, Kind::Bank, Kind::Telefon, Kind::Datum];
    for (p, kind) in patterns().iter().zip(kinds) {
        spans.extend(p.find_iter(text).flatten().map(|m| (m.start(), m.end(), kind)));
    }
    spans.extend(id_label().captures_iter(text).flatten().filter_map(|c| c.name("value")).map(|m| (m.start(), m.end(), Kind::Nummer)));
    for term in extra {
        if let Some(p) = exact_pattern(term) {
            spans.extend(p.find_iter(text).flatten().map(|m| (m.start(), m.end(), Kind::Begriff)));
        }
    }
    let mut missed: HashSet<String> = HashSet::new();
    if !text.trim().is_empty() {
        for chunk in model_chunks(text.trim(), 1650, 220) {
            cancel.check()?;
            for finding in detector(&chunk)? {
                let term = finding.text.trim().to_string();
                let Some(p) = exact_pattern(&term) else { continue };
                let hits: Vec<_> = p.find_iter(text).flatten().collect();
                if hits.is_empty() {
                    missed.insert(term);
                }
                spans.extend(hits.iter().map(|m| (m.start(), m.end(), finding.kind)));
            }
        }
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (lo, hi, kind) in spans {
        let covered: Vec<_> = index.positions.iter().filter(|(s, e, _, _)| *s < hi && *e > lo).collect();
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
    Ok(Found { hits: out, unmatched: missed.len() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Segment;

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
}
