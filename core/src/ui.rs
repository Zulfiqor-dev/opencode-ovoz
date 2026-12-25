//! What the program says, in Uzbek or English.

use std::sync::atomic::{AtomicBool, Ordering};

static UZBEK: AtomicBool = AtomicBool::new(false);

pub fn set(code: &str) {
    UZBEK.store(code == "uz", Ordering::Relaxed);
}

pub fn uzbek() -> bool {
    UZBEK.load(Ordering::Relaxed)
}

/// `tr!("o'zbekcha", "English")`, with format! arguments after them taken from the scope.
#[macro_export]
macro_rules! tr {
    ($uz:literal, $en:literal) => {
        if $crate::ui::uzbek() { format!($uz) } else { format!($en) }
    };
}
