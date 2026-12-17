//! Markierungen (zu schwärzende oder zu ersetzende Stellen) und konsistente Platzhalter.
use crate::geom::Rect;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Art einer Fundstelle. Bestimmt den Platzhalter bei der Pseudonymisierung.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Person,
    Adresse,
    Datum,
    Telefon,
    Email,
    Bank,
    Nummer,
    Gesundheit,
    Begriff,
    Sonstiges,
    Manuell,
    /// Unterschrift, Paraphe oder Stempel (Tinte ohne erkannte Schrift).
    Unterschrift,
    /// Unsicher gelesene oder unlesbare Schrift (meist Handschrift).
    Handschrift,
}

impl Kind {
    /// Wort im Platzhalter, z. B. „Person“ in „Person 1“ (englisch: „Person 1“, „Address 1“ …).
    pub fn label(self) -> &'static str {
        self.label_in(crate::lang::is_english())
    }

    pub fn label_in(self, english: bool) -> &'static str {
        let (de, en) = match self {
            Kind::Person => ("Person", "Person"),
            Kind::Adresse => ("Adresse", "Address"),
            Kind::Datum => ("Datum", "Date"),
            Kind::Telefon => ("Telefon", "Phone"),
            Kind::Email => ("E-Mail", "Email"),
            Kind::Bank => ("Konto", "Account"),
            Kind::Nummer => ("Nummer", "Number"),
            Kind::Gesundheit => ("Gesundheit", "Health"),
            Kind::Unterschrift => ("Unterschrift", "Signature"),
            Kind::Handschrift => ("Handschrift", "Handwriting"),
            Kind::Begriff | Kind::Sonstiges | Kind::Manuell => ("Angabe", "Item"),
        };
        crate::lang::pick(english, de, en)
    }

    /// Wert aus der Modellantwort (`art`).
    pub fn from_model(art: &str) -> Kind {
        match art.trim().to_lowercase().as_str() {
            "person" | "name" => Kind::Person,
            "adresse" | "anschrift" | "address" => Kind::Adresse,
            "datum" | "geburtsdatum" | "date" => Kind::Datum,
            "telefon" | "phone" => Kind::Telefon,
            "email" | "e-mail" => Kind::Email,
            "bank" | "konto" | "iban" | "karte" | "account" | "card" => Kind::Bank,
            "nummer" | "id" | "number" => Kind::Nummer,
            "gesundheit" | "health" => Kind::Gesundheit,
            _ => Kind::Sonstiges,
        }
    }
}

/// Eine Stelle auf einer Seite. Positionen in PDF-Punkten, Ursprung oben links.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mark {
    pub id: u32,
    pub page: u32,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub text: String,
    pub kind: Kind,
    /// Gleicher Schlüssel = gleicher Platzhalter (normalisierter Text).
    pub key: String,
    pub manual: bool,
}

impl Mark {
    pub fn rect(&self) -> Rect {
        Rect { left: self.left, top: self.top, right: self.right, bottom: self.bottom }
    }
}

/// Kleinschreibung ohne Satzzeichen und Leerraum, damit „Müller“ und „MÜLLER,“ gleich zählen.
pub fn normalize(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Vergibt Platzhalter wie „Person 1“. Gleiche Angaben bekommen in allen Dateien denselben.
#[derive(Default)]
pub struct Pseudonyms {
    labels: HashMap<(Kind, String), String>,
    counts: HashMap<&'static str, u32>,
}

impl Pseudonyms {
    pub fn label(&mut self, kind: Kind, key: &str) -> String {
        if let Some(l) = self.labels.get(&(kind, key.to_string())) {
            return l.clone();
        }
        let base = kind.label();
        let n = self.counts.entry(base).or_insert(0);
        *n += 1;
        let label = format!("{base} {n}");
        self.labels.insert((kind, key.to_string()), label.clone());
        label
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_value_same_placeholder_across_calls() {
        let mut p = Pseudonyms::default();
        let a = p.label(Kind::Person, &normalize("Anna Müller"));
        let b = p.label(Kind::Person, &normalize("Bernd Schulz"));
        let a2 = p.label(Kind::Person, &normalize("ANNA MÜLLER,"));
        let mail = p.label(Kind::Email, "x");
        assert_eq!((a.as_str(), b.as_str(), a2.as_str(), mail.as_str()), ("Person 1", "Person 2", "Person 1", "E-Mail 1"));
    }

    #[test]
    fn english_labels() {
        assert_eq!(Kind::Adresse.label_in(true), "Address");
        assert_eq!(Kind::Adresse.label_in(false), "Adresse");
    }

    #[test]
    fn model_kinds_map_to_known_kinds() {
        assert_eq!(Kind::from_model("Person"), Kind::Person);
        assert_eq!(Kind::from_model("IBAN"), Kind::Bank);
        assert_eq!(Kind::from_model("irgendwas"), Kind::Sonstiges);
    }
}
