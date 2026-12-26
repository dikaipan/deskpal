//! Bahasa antarmuka laptop: Indonesia atau Inggris (ADR-024).

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Globalization::GetUserDefaultUILanguage;

static ENGLISH: AtomicBool = AtomicBool::new(false);
const FILE: &str = "language.txt";
/// Primary language id Windows untuk Indonesia.
const LANG_INDONESIAN: u16 = 0x21;

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// Pilihan tersimpan; tanpa itu mengikuti bahasa tampilan Windows. Tes tidak memanggil ini.
pub fn load(dir: &Path) {
    let english = match std::fs::read_to_string(dir.join(FILE)) {
        Ok(saved) => saved.trim() == "en",
        // SAFETY: tanpa prasyarat.
        Err(_) => (unsafe { GetUserDefaultUILanguage() } & 0x3ff) != LANG_INDONESIAN,
    };
    ENGLISH.store(english, Ordering::Relaxed);
}

/// Berlaku langsung; gagal menyimpan hanya berarti pilihan tidak diingat.
pub fn set(dir: &Path, english: bool) {
    ENGLISH.store(english, Ordering::Relaxed);
    let _ = std::fs::write(dir.join(FILE), if english { "en" } else { "id" });
}

pub fn tr(id: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { id }
}

/// `format!` dengan dua kalimat; argumennya sama untuk keduanya.
#[macro_export]
macro_rules! trf {
    ($id:literal, $en:literal $($rest:tt)*) => {
        if $crate::lang::english() {
            format!($en $($rest)*)
        } else {
            format!($id $($rest)*)
        }
    };
}
