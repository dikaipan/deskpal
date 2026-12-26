//! Clipboard teks dua arah. Default nonaktif; aktif hanya bila laptop meminta dan HP menyetujui.
//! Keadaan dipisah dari API Windows agar bisa diuji. Isi clipboard tidak pernah dicatat di log.

use link_proto::{MAX_CLIPBOARD, Message};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};

/// `CF_UNICODETEXT` (winuser.h).
const CF_UNICODETEXT: u32 = 13;
fn off() -> &'static str {
    crate::lang::tr("Clipboard nonaktif", "Clipboard off")
}

/// Isi clipboard Windows saat dibaca.
pub enum Read {
    /// Sedang dipakai aplikasi lain; coba lagi nanti.
    Busy,
    /// Bukan teks.
    NotText,
    TooLarge,
    Text(String),
}

pub trait Clipboard {
    fn sequence(&self) -> u32;
    fn read(&mut self) -> Read;
    /// `false` = clipboard sedang dipakai; coba lagi.
    fn write(&mut self, text: &str) -> bool;
}

pub struct ClipboardSync {
    requested: bool,
    active: bool,
    sequence: u32,
    incoming: Option<String>,
    status: String,
}

impl ClipboardSync {
    pub fn new(sequence: u32) -> Self {
        Self {
            requested: false,
            active: false,
            sequence,
            incoming: None,
            status: off().into(),
        }
    }

    pub fn requested(&self) -> bool {
        self.requested
    }

    /// Kosong bila clipboard nonaktif (tidak perlu ditampilkan).
    pub fn status(&self) -> &str {
        if self.status == off() {
            ""
        } else {
            &self.status
        }
    }

    /// Menu "Clipboard dua arah".
    pub fn toggle(&mut self, clipboard: &impl Clipboard) -> Message {
        self.requested = !self.requested;
        self.active = false;
        self.incoming = None;
        self.sequence = clipboard.sequence();
        self.status = if self.requested {
            crate::lang::tr(
                "Clipboard: menunggu izin HP",
                "Clipboard: waiting for the phone's permission",
            )
            .into()
        } else {
            off().into()
        };
        Message::ClipboardEnable(self.requested)
    }

    /// `CLIPBOARD_STATE` dari HP.
    pub fn on_state(&mut self, active: bool, message: &str) {
        self.active = active;
        self.incoming = None;
        self.status = message.to_owned();
    }

    /// `CLIPBOARD_TEXT` dari HP.
    pub fn on_text(&mut self, text: String) {
        if self.requested && self.active {
            self.incoming = Some(text);
        }
    }

    /// Dipanggil berkala di thread jendela; mengembalikan pesan untuk HP bila ada teks baru.
    pub fn tick(&mut self, clipboard: &mut impl Clipboard) -> Option<Message> {
        if !self.requested || !self.active {
            // Yang disalin sebelum aktif tidak ikut terkirim.
            self.sequence = clipboard.sequence();
            self.incoming = None;
            return None;
        }
        if let Some(text) = &self.incoming {
            // Salinan lokal yang lebih baru tidak boleh tertimpa.
            if clipboard.sequence() != self.sequence || text.contains('\0') {
                self.incoming = None;
            } else if clipboard.write(text) {
                self.incoming = None;
                // Teks dari HP tidak dikirim balik sebagai gema.
                self.sequence = clipboard.sequence();
            }
        }
        let sequence = clipboard.sequence();
        if sequence == self.sequence {
            return None;
        }
        let read = clipboard.read();
        if matches!(read, Read::Busy) {
            return None;
        }
        self.sequence = sequence;
        match read {
            Read::Text(text) if text.len() <= MAX_CLIPBOARD => Some(Message::ClipboardText(text)),
            Read::Text(_) | Read::TooLarge => {
                self.status = crate::lang::tr(
                    "Teks clipboard melebihi 60 KB",
                    "Clipboard text is over 60 KB",
                )
                .into();
                None
            }
            Read::Busy | Read::NotText => None,
        }
    }
}

/// Clipboard Windows milik jendela `0`.
pub struct WindowsClipboard(pub HWND);

impl Clipboard for WindowsClipboard {
    fn sequence(&self) -> u32 {
        // SAFETY: tanpa prasyarat.
        unsafe { GetClipboardSequenceNumber() }
    }

    fn read(&mut self) -> Read {
        // SAFETY: handle clipboard hanya dibaca selama clipboard terbuka dan terkunci; panjang
        // dibatasi GlobalSize.
        unsafe {
            if OpenClipboard(Some(self.0)).is_err() {
                return Read::Busy;
            }
            let result = match GetClipboardData(CF_UNICODETEXT) {
                Ok(handle) => {
                    let memory = HGLOBAL(handle.0);
                    let units = GlobalSize(memory) / 2;
                    let data = GlobalLock(memory).cast::<u16>();
                    let result = if data.is_null() {
                        Read::NotText
                    } else if units > MAX_CLIPBOARD + 1 {
                        Read::TooLarge
                    } else {
                        let all = std::slice::from_raw_parts(data, units);
                        match all.iter().position(|&c| c == 0) {
                            Some(end) => match String::from_utf16(&all[..end]) {
                                Ok(text) => Read::Text(text),
                                Err(_) => Read::NotText,
                            },
                            None => Read::NotText,
                        }
                    };
                    if !data.is_null() {
                        let _ = GlobalUnlock(memory);
                    }
                    result
                }
                Err(_) => Read::NotText,
            };
            let _ = CloseClipboard();
            result
        }
    }

    fn write(&mut self, text: &str) -> bool {
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        // SAFETY: memori dialokasikan seukuran `wide`; setelah SetClipboardData berhasil,
        // pemiliknya adalah sistem, selain itu dibebaskan di sini.
        unsafe {
            if OpenClipboard(Some(self.0)).is_err() {
                return false;
            }
            let mut done = false;
            if let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) {
                let data = GlobalLock(memory).cast::<u16>();
                if !data.is_null() {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), data, wide.len());
                    let _ = GlobalUnlock(memory);
                    done = EmptyClipboard().is_ok()
                        && SetClipboardData(CF_UNICODETEXT, Some(HANDLE(memory.0))).is_ok();
                }
                if !done {
                    let _ = GlobalFree(Some(memory));
                }
            }
            let _ = CloseClipboard();
            done
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        sequence: u32,
        text: String,
    }

    impl Fake {
        fn copy(&mut self, text: &str) {
            self.text = text.into();
            self.sequence += 1;
        }
    }

    impl Clipboard for Fake {
        fn sequence(&self) -> u32 {
            self.sequence
        }
        fn read(&mut self) -> Read {
            Read::Text(self.text.clone())
        }
        fn write(&mut self, text: &str) -> bool {
            self.copy(text);
            true
        }
    }

    fn active() -> (ClipboardSync, Fake) {
        let mut pc = Fake::default();
        let mut sync = ClipboardSync::new(pc.sequence);
        assert_eq!(sync.toggle(&pc), Message::ClipboardEnable(true));
        sync.on_state(true, "Clipboard aktif");
        assert_eq!(sync.tick(&mut pc), None);
        (sync, pc)
    }

    #[test]
    fn nothing_leaves_while_off_and_old_content_is_not_exported() {
        let mut pc = Fake::default();
        let mut sync = ClipboardSync::new(0);
        pc.copy("rahasia lama");
        assert_eq!(sync.tick(&mut pc), None);
        sync.toggle(&pc);
        sync.on_state(true, "Clipboard aktif");
        assert_eq!(sync.tick(&mut pc), None);
    }

    #[test]
    fn new_copy_is_sent_once() {
        let (mut sync, mut pc) = active();
        pc.copy("halo");
        assert_eq!(
            sync.tick(&mut pc),
            Some(Message::ClipboardText("halo".into()))
        );
        assert_eq!(sync.tick(&mut pc), None);
    }

    #[test]
    fn text_from_phone_is_written_and_not_echoed() {
        let (mut sync, mut pc) = active();
        sync.on_text("dari HP".into());
        assert_eq!(sync.tick(&mut pc), None);
        assert_eq!(pc.text, "dari HP");
    }

    #[test]
    fn newer_local_copy_wins_over_incoming() {
        let (mut sync, mut pc) = active();
        sync.on_text("dari HP".into());
        pc.copy("lokal");
        assert_eq!(
            sync.tick(&mut pc),
            Some(Message::ClipboardText("lokal".into()))
        );
        assert_eq!(pc.text, "lokal");
    }

    #[test]
    fn too_large_text_is_not_sent() {
        let (mut sync, mut pc) = active();
        pc.copy(&"a".repeat(MAX_CLIPBOARD + 1));
        assert_eq!(sync.tick(&mut pc), None);
        assert!(sync.status().contains("60 KB"));
    }

    #[test]
    fn switching_off_stops_both_directions() {
        let (mut sync, mut pc) = active();
        assert_eq!(sync.toggle(&pc), Message::ClipboardEnable(false));
        pc.copy("x");
        assert_eq!(sync.tick(&mut pc), None);
        sync.on_text("y".into());
        assert_eq!(sync.tick(&mut pc), None);
        assert_eq!(pc.text, "x");
    }
}
