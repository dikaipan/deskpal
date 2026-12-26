//! Undangan relay (ADR-025): satu berkas berisi kode HP dan kode laptop.
//! Kode laptop disimpan untuk dipakai; kode HP menunggu sampai HP menerimanya lewat Wi-Fi.

use std::io;
use std::path::Path;

use link_proto::relay::{Code, LAPTOP_CODE, PHONE_CODE};

/// Kode laptop di samping `trusted.dat`; dibaca jendela pemilih.
pub const LAPTOP_FILE: &str = "relay.txt";
/// Kode HP yang belum dikirim.
const PHONE_FILE: &str = "relay-phone.txt";

/// `(kode HP, kode laptop)` bila keduanya ada dan milik pendaftaran yang sama.
pub fn parse(text: &str) -> Option<(String, String)> {
    let find = |prefix| {
        text.trim_start_matches('\u{feff}')
            .lines()
            .map(str::trim)
            .find_map(|line| Some((line.to_owned(), Code::parse(prefix, line)?)))
    };
    let (phone, p) = find(PHONE_CODE)?;
    let (laptop, l) = find(LAPTOP_CODE)?;
    (p.host == l.host && p.port == l.port && p.device == l.device).then_some((phone, laptop))
}

/// Membaca berkas undangan dan menyimpan kedua kode. Mengembalikan kode laptop.
pub fn import(file: &Path, data_dir: &Path) -> io::Result<String> {
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidData,
            crate::lang::tr(
                "Berkas ini bukan undangan Deskpal.",
                "This file is not a Deskpal invitation.",
            ),
        )
    };
    // Undangan hanya beberapa baris.
    if std::fs::metadata(file)?.len() > 4096 {
        return Err(invalid());
    }
    let (phone, laptop) = parse(&std::fs::read_to_string(file)?).ok_or_else(invalid)?;
    std::fs::create_dir_all(data_dir)?;
    std::fs::write(data_dir.join(PHONE_FILE), phone)?;
    std::fs::write(data_dir.join(LAPTOP_FILE), &laptop)?;
    Ok(laptop)
}

/// Kode HP yang menunggu dikirim.
pub fn pending(data_dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(data_dir.join(PHONE_FILE)).ok()?;
    Code::parse(PHONE_CODE, &text).map(|_| text.trim().to_owned())
}

/// Jawaban HP: tersimpan atau ditolak mengakhiri tawaran; "tidak diizinkan" (3) dicoba lagi
/// setelah laptop dipercaya.
pub fn answered(data_dir: &Path, status: u8) {
    println!(
        "{}",
        match status {
            1 => "HP menyimpan server internet",
            2 => "HP menolak server internet",
            _ => "HP belum mengizinkan: pilih Percayai saat memasangkan",
        }
    );
    if matches!(status, 1 | 2) {
        let _ = std::fs::remove_file(data_dir.join(PHONE_FILE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(prefix: &str, device: u8) -> String {
        Code {
            host: "relay.example".into(),
            port: 47900,
            device: [device; 16],
            key: [2; 32],
            pin: [3; 32],
        }
        .format(prefix)
    }

    #[test]
    fn invitation_needs_both_codes_of_one_device() {
        let (phone, laptop) = (code(PHONE_CODE, 1), code(LAPTOP_CODE, 1));
        let text = format!("\u{feff}id\r\n\r\nKode HP:\r\n{phone}\r\n{laptop}\r\n");
        assert_eq!(parse(&text), Some((phone.clone(), laptop.clone())));
        assert_eq!(parse(&phone), None);
        assert_eq!(parse(&format!("{phone}\n{}", code(LAPTOP_CODE, 9))), None);
    }

    #[test]
    fn phone_code_stays_until_the_phone_answers() {
        let dir = std::env::temp_dir().join(format!("deskpal-invite-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("budi.deskpal");
        let text = format!("{}\n{}\n", code(PHONE_CODE, 1), code(LAPTOP_CODE, 1));
        std::fs::write(&file, text).unwrap();
        assert_eq!(import(&file, &dir).unwrap(), code(LAPTOP_CODE, 1));
        answered(&dir, 3);
        assert_eq!(pending(&dir), Some(code(PHONE_CODE, 1)));
        answered(&dir, 1);
        assert_eq!(pending(&dir), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
