//! Feste Muster, Textindex und Zuordnung von Fundstellen zu Seitenbereichen.
use crate::geom::{Lines, Rect};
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
    pub positions: Vec<(usize, usize, Rect)>,
}

pub fn indexed_text(lines: &Lines) -> Indexed {
    let mut text = String::new();
    let mut positions = Vec::new();
    for row in lines {
        for (i, seg) in row.iter().enumerate() {
            if i > 0 {
                text.push(' ');
            }
            let start = text.len();
            text.push_str(&seg.text);
            positions.push((start, text.len(), seg.rect));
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

/// Ergebnis für eine Seitenquelle: zu schwärzende Bereiche und Anzahl nicht zuordenbarer Modellfunde.
pub struct Masks {
    pub rects: Vec<Rect>,
    pub unmatched: usize,
}

pub fn masks_for(
    lines: &Lines,
    detector: &mut dyn FnMut(&str) -> Result<Vec<String>>,
    extra: &[String],
    cancel: &Cancel,
) -> Result<Masks> {
    let index = indexed_text(lines);
    let text = &index.text;
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut missed: HashSet<String> = HashSet::new();
    for p in patterns() {
        spans.extend(p.find_iter(text).flatten().map(|m| (m.start(), m.end())));
    }
    spans.extend(id_label().captures_iter(text).flatten().filter_map(|c| c.name("value")).map(|m| (m.start(), m.end())));
    for term in extra {
        if let Some(p) = exact_pattern(term) {
            spans.extend(p.find_iter(text).flatten().map(|m| (m.start(), m.end())));
        }
    }
    if !text.trim().is_empty() {
        for chunk in model_chunks(text.trim(), 1650, 220) {
            cancel.check()?;
            for term in detector(&chunk)? {
                let term = term.trim().to_string();
                let Some(p) = exact_pattern(&term) else { continue };
                let hits: Vec<_> = p.find_iter(text).flatten().collect();
                if hits.is_empty() {
                    missed.insert(term);
                }
                spans.extend(hits.iter().map(|m| (m.start(), m.end())));
            }
        }
    }
    let mut seen = HashSet::new();
    let rects = index
        .positions
        .iter()
        .filter(|(s, e, _)| spans.iter().any(|(lo, hi)| s < hi && e > lo))
        .filter(|(_, _, r)| seen.insert(r.key()))
        .map(|(_, _, r)| *r)
        .collect();
    Ok(Masks { rects, unmatched: missed.len() })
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
    fn masked(words: &[&str], extra: &[String]) -> Vec<Rect> {
        let lines = vec![line(words)];
        masks_for(&lines, &mut |_| Ok(vec![]), extra, &Cancel::default()).unwrap().rects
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
        assert_eq!(masked(&["Registrierungsnummer:", "HRB", "120889"], &[]).len(), 2);
    }

    #[test]
    fn extra_terms_match_across_segments() {
        let extra = vec!["Maria Mustermann".to_string()];
        assert_eq!(masked(&["Frau", "Maria", "Mustermann"], &extra).len(), 2);
    }

    #[test]
    fn model_terms_are_located_or_counted_as_unmatched() {
        let lines = vec![line(&["Herr", "Schulze", "kam"])];
        let m = masks_for(&lines, &mut |_| Ok(vec!["Schulze".into(), "Erfunden".into()]), &[], &Cancel::default()).unwrap();
        assert_eq!((m.rects.len(), m.unmatched), (1, 1));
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
        assert!(masks_for(&lines, &mut |_| Ok(vec![]), &[], &cancel).is_err());
    }
}
