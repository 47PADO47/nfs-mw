//! The launcher has its own language and Fluent catalogue.

mod catalog;
mod language;
pub mod mod_reason;
pub mod tables;

pub use blackbox_i18n::Args;
pub use language::Language;

use std::sync::atomic::{AtomicBool, Ordering};

static RUSSIAN: AtomicBool = AtomicBool::new(false);

pub fn current() -> Language {
    match RUSSIAN.load(Ordering::Relaxed) {
        true => Language::Ru,
        false => Language::En,
    }
}

pub fn set(language: Language) {
    RUSSIAN.store(language == Language::Ru, Ordering::Relaxed);
}

pub fn text(id: &str, args: &Args) -> String {
    text_for(current(), id, args)
}

pub fn text_for(language: Language, id: &str, args: &Args) -> String {
    catalog::strings(language).text("launcher", id, args)
}

macro_rules! t {
    ($id:literal) => {
        $crate::i18n::text($id, &$crate::i18n::Args::new())
    };
    ($id:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::text($id, &$crate::i18n::Args::new()$(.with(stringify!($name), $value))+)
    };
}
pub(crate) use t;
