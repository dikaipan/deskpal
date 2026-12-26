//! Jendela kecil "memulihkan" saat koneksi putus; menutupnya menghentikan percobaan.

use std::time::Duration;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, DispatchMessageW, IsWindow, MSG, PM_REMOVE, PeekMessageW, SW_HIDE, SW_SHOW,
    ShowWindow, TranslateMessage,
};

use super::progress;
use crate::error::Result;
use crate::link::now_us;

/// HP menahan sesi 300 detik; client berhenti mencoba sedikit sebelumnya.
const RETRY_WINDOW_US: i64 = 290_000_000;
const RETRY_GAP_US: i64 = 2_000_000;

pub(super) enum Wait {
    Retry,
    Cancelled,
    Expired,
}

pub(super) struct RecoveryWindow {
    hwnd: HWND,
    deadline_us: i64,
}

impl RecoveryWindow {
    pub fn open() -> Result<Self> {
        let hwnd = progress::create(progress::Status::recovering(), true)?;
        Ok(Self {
            hwnd,
            deadline_us: now_us() + RETRY_WINDOW_US,
        })
    }

    /// Menunggu jeda antar percobaan sambil tetap melayani pesan jendela.
    pub fn wait_before_retry(&self) -> Wait {
        // SAFETY: jendela dan antrean pesan milik thread ini.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_SHOW);
            }
            let next = now_us() + RETRY_GAP_US;
            while IsWindow(Some(self.hwnd)).as_bool() && now_us() < next {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            if !IsWindow(Some(self.hwnd)).as_bool() {
                Wait::Cancelled
            } else if now_us() >= self.deadline_us {
                Wait::Expired
            } else {
                Wait::Retry
            }
        }
    }

    pub fn hide(&self) {
        // SAFETY: jendela milik thread ini; gagal bila sudah ditutup (tidak apa-apa).
        let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
    }
}

impl Drop for RecoveryWindow {
    fn drop(&mut self) {
        // SAFETY: sama seperti di atas.
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
