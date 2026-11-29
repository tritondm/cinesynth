//! Sprache der Oberfläche (Deutsch / Englisch). Ein globaler Schalter,
//! damit jeder Text einfach `l("Deutsch", "English")` schreiben kann.
use std::sync::atomic::{AtomicBool, Ordering};

static EN: AtomicBool = AtomicBool::new(false);

pub fn set_en(on: bool) {
    EN.store(on, Ordering::Relaxed);
}

pub fn en() -> bool {
    EN.load(Ordering::Relaxed)
}

/// Text in der aktuellen Sprache
pub fn l(de: &'static str, en: &'static str) -> &'static str {
    if self::en() { en } else { de }
}

/// `format!` in der aktuellen Sprache: `lf!("Spur {}", "Track {}", n)`
#[macro_export]
macro_rules! lf {
    ($de:literal, $en:literal $(, $a:expr)* $(,)?) => {
        if $crate::lang::en() { format!($en $(, $a)*) } else { format!($de $(, $a)*) }
    };
}
