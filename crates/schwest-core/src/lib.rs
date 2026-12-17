//! Kern von Schwest: Regeln, Modellanbindung, Rendering, OCR und PDF-Ausgabe.
pub mod geom;
pub mod hand;
pub mod ink;
pub mod lang;
pub mod update;
pub mod llm;
pub mod marks;
pub mod ocr;
pub mod pages;
pub mod paint;
pub mod pdfout;
pub mod redact;
pub mod rules;
pub mod runtime;

pub use pdfium_render::prelude::Pdfium;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{}", lang::tr("Abgebrochen.", "Cancelled."))]
    Cancelled,
    #[error("{0}")]
    Msg(String),
}

impl Error {
    pub fn msg(text: impl Into<String>) -> Self {
        Error::Msg(text.into())
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Msg(format!("{} {e}", lang::tr("Dateifehler:", "File error:")))
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Abbruchsignal, das aus jedem Thread gesetzt werden kann.
#[derive(Default)]
pub struct Cancel(AtomicBool);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn reset(&self) {
        self.0.store(false, Ordering::SeqCst);
    }
    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
    pub fn check(&self) -> Result<()> {
        if self.is_set() { Err(Error::Cancelled) } else { Ok(()) }
    }
}
