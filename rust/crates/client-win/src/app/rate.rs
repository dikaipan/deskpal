//! Ajakan mendukung di GitHub, hanya setelah aplikasi beberapa kali dipakai dengan berhasil.

use std::path::Path;

use super::{credit, dialog};
use crate::lang::tr;

const FILE: &str = "rate.txt";
/// Sambungan berhasil sebelum ajakan pertama, dan jarak sebelum ditanya lagi.
const EVERY: u32 = 3;

/// Dipanggil setelah sesi selesai dengan baik. Gagal baca/tulis hanya berarti tidak bertanya.
pub(super) fn after_session(dir: &Path) {
    let path = dir.join(FILE);
    let saved = std::fs::read_to_string(&path).unwrap_or_default();
    let Some((uses, ask_at)) = count(&saved) else {
        return;
    };
    let save = |text: String| {
        let _ = std::fs::write(&path, text);
    };
    save(format!("{uses} {ask_at}"));
    if uses < ask_at {
        return;
    }
    let answer = dialog::ask(
        &dialog::Content {
            step: None,
            title: tr("Suka Deskpal?", "Enjoying Deskpal?"),
            body: tr(
                "Dibuat oleh Handika Juliansyah. Kalau Deskpal membantu Anda, dukung di GitHub.",
                "Made by Handika Juliansyah. If Deskpal helps you, show your support on GitHub.",
            ),
            code: None,
            primary: tr("Dukung di GitHub", "Support on GitHub"),
            secondary: tr("Nanti", "Later"),
        },
        Some(tr("Jangan tanya lagi", "Don't ask again")),
    );
    match answer {
        Ok(dialog::Answer::Primary) => {
            credit::open();
            save("off".to_owned());
        }
        Ok(dialog::Answer::Extra) => save("off".to_owned()),
        Ok(dialog::Answer::Secondary) => save(format!("{uses} {}", uses + EVERY)),
        Err(_) => {}
    }
}

/// Isi berkas `jumlah batas` setelah ditambah satu pemakaian; `None` = jangan tanya lagi.
fn count(saved: &str) -> Option<(u32, u32)> {
    if saved.trim() == "off" {
        return None;
    }
    let mut parts = saved.split_whitespace().map(|p| p.parse::<u32>().ok());
    let uses = parts.next().flatten().unwrap_or(0);
    let ask_at = parts.next().flatten().unwrap_or(EVERY);
    Some((uses.saturating_add(1), ask_at))
}

#[cfg(test)]
mod tests {
    use super::count;

    #[test]
    fn asks_only_after_several_uses_and_respects_off() {
        assert_eq!(count(""), Some((1, 3)));
        assert_eq!(count("2 3"), Some((3, 3)));
        assert_eq!(count("3 6"), Some((4, 6)));
        assert_eq!(count("off"), None);
    }
}
