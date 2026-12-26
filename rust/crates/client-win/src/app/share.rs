//! Fitur sesi di thread jendela: audio, clipboard, dan kirim file. Setara bagian `DataExchange`
//! dan `AudioClient` di `App.cpp`.

use std::path::PathBuf;

use link_proto::{Message, capability};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};

use crate::audio::AudioClient;
use crate::link::{DataChannel, LinkSender};
use crate::share::clipboard::{Clipboard, ClipboardSync, WindowsClipboard};
use crate::share::transfer::FileSender;

pub(super) struct Sharing {
    capabilities: u32,
    sender: LinkSender,
    audio_channel: DataChannel,
    audio: AudioClient,
    audio_on: bool,
    clipboard: ClipboardSync,
    windows_clipboard: WindowsClipboard,
    files: Option<FileSender>,
}

impl Sharing {
    pub fn new(
        hwnd: HWND,
        capabilities: u32,
        sender: LinkSender,
        audio_channel: DataChannel,
        file_channel: DataChannel,
        audio_on: bool,
    ) -> Self {
        let windows_clipboard = WindowsClipboard(hwnd);
        let files = if capabilities & capability::FILE_DROP != 0 {
            FileSender::new(file_channel)
                .map_err(|e| println!("kirim file tidak tersedia: {e}"))
                .ok()
        } else {
            None
        };
        // SAFETY: jendela milik thread ini.
        unsafe { DragAcceptFiles(hwnd, files.is_some()) };
        let mut sharing = Self {
            capabilities,
            sender,
            audio_channel,
            audio: AudioClient::default(),
            audio_on,
            clipboard: ClipboardSync::new(windows_clipboard.sequence()),
            windows_clipboard,
            files,
        };
        if sharing.has_audio() && audio_on {
            sharing.start_audio();
        }
        sharing
    }

    pub fn has_audio(&self) -> bool {
        self.capabilities & capability::AUDIO != 0
    }

    pub fn has_clipboard(&self) -> bool {
        self.capabilities & capability::CLIPBOARD != 0
    }

    pub fn audio_on(&self) -> bool {
        self.audio_on
    }

    fn start_audio(&mut self) {
        self.audio
            .start(self.audio_channel.clone(), self.sender.clone());
    }

    /// Menu "Audio laptop"; mengembalikan keadaan baru.
    pub fn toggle_audio(&mut self) -> bool {
        self.audio_on = !self.audio_on;
        if self.audio_on {
            self.start_audio();
        } else {
            self.audio.stop();
        }
        self.audio_on
    }

    /// Menu "Clipboard dua arah"; mengembalikan keadaan baru.
    pub fn toggle_clipboard(&mut self) -> bool {
        let message = self.clipboard.toggle(&self.windows_clipboard);
        self.sender.send(&message);
        self.clipboard.requested()
    }

    pub fn on_clipboard_state(&mut self, active: bool, message: &str) {
        self.clipboard.on_state(active, message);
    }

    pub fn on_clipboard_text(&mut self, text: String) {
        self.clipboard.on_text(text);
    }

    pub fn tick(&mut self) {
        if let Some(message @ Message::ClipboardText(_)) =
            self.clipboard.tick(&mut self.windows_clipboard)
        {
            self.sender.send(&message);
        }
    }

    /// `WM_DROPFILES`.
    pub fn drop_files(&mut self, drop: HDROP) {
        let mut paths = Vec::new();
        // SAFETY: `drop` valid sampai DragFinish; buffer seukuran panjang yang dilaporkan.
        unsafe {
            let count = DragQueryFileW(drop, u32::MAX, None);
            for index in 0..count {
                let length = DragQueryFileW(drop, index, None) as usize;
                let mut name = vec![0u16; length + 1];
                let copied = DragQueryFileW(drop, index, Some(&mut name)) as usize;
                name.truncate(copied);
                if let Ok(path) = String::from_utf16(&name) {
                    paths.push(PathBuf::from(path));
                }
            }
            DragFinish(drop);
        }
        if let Some(files) = &self.files {
            files.queue(paths);
        }
    }

    /// Bagian judul jendela, mis. "Audio laptop aktif  ·  Clipboard aktif".
    pub fn status(&self) -> Vec<String> {
        let mut parts = Vec::new();
        if self.has_audio() {
            let audio = self.audio.status();
            parts.push(
                if audio.starts_with(crate::lang::tr("Audio tidak tersedia", "Audio unavailable")) {
                    crate::lang::tr("Audio belum tersedia", "Audio not available yet").into()
                } else {
                    audio
                },
            );
        }
        if !self.clipboard.status().is_empty() {
            parts.push(self.clipboard.status().to_owned());
        }
        if let Some(files) = &self.files
            && !files.status().is_empty()
        {
            parts.push(files.status());
        }
        parts
    }

    /// Status lengkap untuk kotak "Info kontrol".
    pub fn details(&self) -> String {
        let mut lines = Vec::new();
        if self.has_audio() {
            lines.push(self.audio.status());
        }
        if let Some(files) = &self.files {
            lines.push(
                crate::lang::tr(
                    "Kirim file: seret file ke jendela ini.",
                    "Send files: drag them onto this window.",
                )
                .into(),
            );
            if !files.status().is_empty() {
                lines.push(files.status());
            }
        }
        if !self.clipboard.status().is_empty() {
            lines.push(self.clipboard.status().to_owned());
        }
        lines.join("\n")
    }

    /// Menutup audio dan pengiriman file sebelum sesi diakhiri.
    pub fn stop(&mut self) {
        self.audio.stop();
        self.files = None;
    }
}
