//! Kegagalan diterjemahkan menjadi "apa yang terjadi" dan "apa yang dilakukan".

pub(super) struct Explanation {
    pub title: &'static str,
    pub body: String,
}

/// Penjelasan khusus mode kabel; `None` = pakai penjelasan umum.
pub(super) fn usb(error: &str) -> Option<Explanation> {
    let body = if let Some(message) = error.strip_prefix("USB: ") {
        message.to_owned()
    } else if [
        "connection closed",
        "os error 1006",
        "I/O",
        "cannot connect",
        "tidak bisa tersambung",
    ]
    .iter()
    .any(|p| error.contains(p))
    {
        crate::lang::tr(
            "1. Buka Deskpal di HP. Statusnya harus Siap disambungkan.\n2. Biarkan kabel USB \
             terpasang dan USB debugging menyala.\n3. Tekan Coba lagi.",
            "1. Open Deskpal on the phone. It must say Ready to connect.\n2. Keep the USB cable plugged in and USB debugging on.\n3. Press Try again.",
        )
        .to_owned()
    } else {
        return None;
    };
    Some(Explanation {
        title: crate::lang::tr("Sambungan USB gagal", "USB connection failed"),
        body,
    })
}

/// `error` adalah teks kesalahan teknis; hanya pesan pairing yang diteruskan apa adanya.
pub(super) fn explain(error: &str) -> Explanation {
    let has = |parts: &[&str]| parts.iter().any(|p| error.contains(p));
    let say = |title: &'static str, body: &str| Explanation {
        title,
        body: body.to_owned(),
    };
    // Pesan dari jalur internet sudah berupa kalimat untuk pengguna.
    if has(&["Lewat internet", "Internet: "]) {
        say(
            crate::lang::tr(
                "Sambungan lewat internet gagal",
                "Internet connection failed",
            ),
            &error.replace("Internet: ", ""),
        )
    } else if has(&["privileged process not connected"]) {
        say(
            crate::lang::tr(
                "Deskpal di HP belum aktif",
                "Deskpal on the phone is not active",
            ),
            crate::lang::tr(
                "1. Buka Deskpal di HP.\n2. Tekan Aktifkan lagi.\n3. Setelah statusnya Siap \
             disambungkan, tekan Coba lagi di sini.\n\nAtau tekan Kembali dan pilih Mirror, yang tidak memerlukannya.",
                "1. Open Deskpal on the phone.\n2. Tap Activate again.\n3. When it says Ready to connect, press Try again here.\n\nOr press Back and choose Mirror, which does not need it.",
            ),
        )
    } else if has(&[
        "Identitas HP berbeda",
        "Sertifikat HP berbeda",
        "identitas HP berubah",
        "identity differs",
        "certificate differs",
    ]) {
        say(
            crate::lang::tr("HP ini tidak dikenali", "This phone is not recognised"),
            crate::lang::tr(
                "Bila Deskpal di HP baru dipasang ulang: tekan Kembali, buka Pengaturan, pilih \
             Pasangkan ulang, lalu Sambungkan.\n\nBila tidak, jangan lanjutkan. Bisa jadi ada \
             perangkat lain yang mengaku sebagai HP Anda.",
                "If Deskpal on the phone was just reinstalled: press Back, open Settings, choose Pair again, then Connect.\n\nIf not, do not continue. Another device may be posing as your phone.",
            ),
        )
    } else if has(&["dipakai laptop lain", "in use by another laptop"]) {
        say(
            crate::lang::tr("HP sedang dipakai", "Phone is in use"),
            crate::lang::tr(
                "HP ini sedang tersambung ke laptop lain. Akhiri sesi di laptop itu atau di HP, lalu \
             coba lagi.",
                "This phone is connected to another laptop. End the session on that laptop or on the phone, then try again.",
            ),
        )
    } else if has(&["Pairing", "pairing"]) {
        Explanation {
            title: crate::lang::tr("Pemasangan tidak selesai", "Pairing did not finish"),
            body: crate::trf!(
                "{}\n\nBiarkan Deskpal terbuka di HP, coba lagi, lalu pilih Sama pada kedua layar \
                 dalam 60 detik.",
                "{}\n\nKeep Deskpal open on the phone, try again, then choose Same on both screens within 60 seconds.",
                if error.starts_with("Pairing") {
                    error
                } else {
                    crate::lang::tr("Kode belum dicocokkan.", "The codes were not compared.")
                }
            ),
        }
    } else if has(&[
        "os error 10060",
        "os error 10061",
        "tidak bisa tersambung",
        "tidak bisa menemukan",
        "cannot connect to",
        "cannot find",
    ]) {
        say(
            crate::lang::tr("HP tidak menjawab", "The phone is not answering"),
            crate::lang::tr(
                "1. Buka Deskpal di HP. Statusnya harus Siap disambungkan.\n2. Pastikan HP dan \
             laptop di Wi-Fi yang sama.\n3. Matikan VPN, dan izinkan Deskpal di firewall Windows.",
                "1. Open Deskpal on the phone. It must say Ready to connect.\n2. Make sure phone and laptop are on the same Wi-Fi.\n3. Turn off VPN, and allow Deskpal in Windows Firewall.",
            ),
        )
    } else if has(&[
        "Sesi di HP sudah berakhir",
        "session on the phone has ended",
    ]) {
        say(
            crate::lang::tr(
                "Sesi di HP sudah berakhir",
                "The session on the phone has ended",
            ),
            crate::lang::tr(
                "Desktop yang tadi tidak bisa dipulihkan. Ini terjadi bila Deskpal di HP mulai ulang, \
             sesi diakhiri di HP, atau sambungan terputus lebih dari 5 menit.\n\nBuka Deskpal di HP, \
             lalu tekan Coba lagi untuk memulai desktop baru.",
                "That desktop cannot be restored. This happens when Deskpal on the phone restarts, the session is ended on the phone, or the connection is lost for more than 5 minutes.\n\nOpen Deskpal on the phone, then press Try again to start a new desktop.",
            ),
        )
    } else if has(&["terputus", "Disconnected", "connection", "I/O", "Resume"]) {
        say(
            crate::lang::tr("Sambungan terputus", "Connection lost"),
            crate::lang::tr(
                "1. Periksa Wi-Fi HP dan laptop.\n2. Buka Deskpal di HP.\n3. Bila sering terjadi, buka \
             Bantuan di HP, bagian Sambungan sering putus.",
                "1. Check Wi-Fi on the phone and laptop.\n2. Open Deskpal on the phone.\n3. If it happens often, open Help on the phone, Disconnects often.",
            ),
        )
    } else {
        say(
            crate::lang::tr("Tidak bisa menyambung", "Cannot connect"),
            crate::lang::tr(
                "1. Buka Deskpal di HP dan pastikan statusnya Siap disambungkan.\n2. Tutup Deskpal di \
             laptop, buka lagi, lalu coba sekali lagi.\n3. Bila tetap gagal, mulai ulang HP.",
                "1. Open Deskpal on the phone and check that it says Ready to connect.\n2. Close Deskpal on the laptop, open it again, and try once more.\n3. If it still fails, restart the phone.",
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::explain;

    #[test]
    fn technical_errors_become_instructions() {
        for (error, title) in [
            (
                "tidak bisa tersambung ke 1.2.3.4:47800 (os error 10060)",
                "HP tidak menjawab",
            ),
            (
                "host refused (code 4): privileged process not connected",
                "Deskpal di HP belum aktif",
            ),
            (
                "Sertifikat HP berbeda dari yang dipercaya",
                "HP ini tidak dikenali",
            ),
            ("Pairing ditolak di HP.", "Pemasangan tidak selesai"),
            ("HP sedang dipakai laptop lain.", "HP sedang dipakai"),
            ("I/O: reset", "Sambungan terputus"),
            ("Sesi di HP sudah berakhir.", "Sesi di HP sudah berakhir"),
            ("bad WELCOME", "Tidak bisa menyambung"),
        ] {
            let shown = explain(error);
            assert_eq!(shown.title, title, "{error}");
            assert!(!shown.body.contains("os error") && !shown.body.contains("--"));
        }
    }
}
