//! Layar tunggu "sedang menghubungkan" dan "memulihkan": supaya jendela tidak pernah hilang begitu
//! saja saat Deskpal masih bekerja.

use std::sync::mpsc::channel;
use std::thread::JoinHandle;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DT_CENTER, DT_SINGLELINE, DT_WORDBREAK, DeleteObject, EndPaint,
    FillRect, InvalidateRect, PAINTSTRUCT, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRect, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GWLP_USERDATA, GetMessageW, GetSystemMetrics, GetWindowLongPtrW, IDC_ARROW, LoadCursorW,
    LoadIconW, MSG, PostMessageW, PostQuitMessage, RegisterClassExW, SM_CXSCREEN, SM_CYSCREEN,
    SW_SHOWNORMAL, SetForegroundWindow, SetTimer, SetWindowLongPtrW, ShowWindow, TranslateMessage,
    WM_APP, WM_NCDESTROY, WM_PAINT, WM_TIMER, WNDCLASSEXW, WS_CAPTION, WS_OVERLAPPED, WS_SYSMENU,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::{instance, theme};
use crate::brand::PRODUCT_NAME;
use crate::error::{Result, win};

const CLASS: PCWSTR = w!("DeskpalProgress");
const CLOSE_NOW: u32 = WM_APP + 41;
const WIDTH: i32 = 530;
const HEIGHT: i32 = 250;

pub(super) struct Status {
    title: String,
    detail: &'static str,
}

impl Status {
    pub fn connecting(phone: &str) -> Self {
        Self {
            title: crate::trf!("Menghubungkan ke {phone}…", "Connecting to {phone}…"),
            detail: crate::lang::tr(
                "Biarkan Deskpal terbuka di HP. Ini hanya perlu beberapa detik.",
                "Keep Deskpal open on the phone. This takes a few seconds.",
            ),
        }
    }

    pub fn approve() -> Self {
        Self {
            title: crate::lang::tr("Setujui di HP", "Approve on the phone").to_owned(),
            detail: crate::lang::tr(
                "Di HP, pilih \"Sama, percayai laptop ini\".",
                "On the phone, choose \"Same, trust this laptop\".",
            ),
        }
    }

    pub fn recovering() -> Self {
        Self {
            title: crate::lang::tr("Sambungan terputus", "Connection lost").to_owned(),
            detail: crate::lang::tr(
                "Memulihkan desktop Anda… Periksa Wi-Fi. Tutup jendela ini untuk berhenti.",
                "Restoring your desktop… Check Wi-Fi. Close this window to stop.",
            ),
        }
    }
}

/// Membuat dan menampilkan jendela di thread ini; pemanggil yang menjalankan pesannya.
pub(super) fn create(status: Status, closable: bool) -> Result<HWND> {
    // SAFETY: kelas dan jendela dibuat di thread ini; `Status` dilepas pada WM_NCDESTROY.
    unsafe {
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(progress_proc),
            hInstance: instance(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(Some(instance()), PCWSTR(std::ptr::without_provenance(1)))
                .unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        // Pendaftaran ulang gagal tanpa akibat.
        RegisterClassExW(&class);
        let scale = GetDpiForSystem() as f32 / 96.0;
        let px = |n: i32| (n as f32 * scale) as i32;
        let style = if closable {
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU
        } else {
            WS_OVERLAPPED | WS_CAPTION
        };
        let mut frame = RECT {
            left: 0,
            top: 0,
            right: px(WIDTH),
            bottom: px(HEIGHT),
        };
        let _ = AdjustWindowRect(&mut frame, style, false);
        let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);
        let hwnd = CreateWindowExW(
            Default::default(),
            CLASS,
            &HSTRING::from(PRODUCT_NAME),
            style,
            (GetSystemMetrics(SM_CXSCREEN) - width) / 2,
            (GetSystemMetrics(SM_CYSCREEN) - height) / 2,
            width,
            height,
            None,
            None,
            Some(instance()),
            None,
        )
        .map_err(win("CreateWindowExW(progress)"))?;
        SetWindowLongPtrW(
            hwnd,
            GWLP_USERDATA,
            Box::into_raw(Box::new(status)) as isize,
        );
        theme::title_bar(hwnd);
        SetTimer(Some(hwnd), 1, 30, None);
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(hwnd);
        Ok(hwnd)
    }
}

/// Layar tunggu dengan thread sendiri, karena penyambungan memblokir thread utama.
pub(super) struct Progress {
    hwnd: usize,
    thread: Option<JoinHandle<()>>,
}

impl Progress {
    /// Gagal membuat jendela bukan alasan membatalkan sambungan.
    pub fn open(status: Status) -> Option<Self> {
        let (tx, rx) = channel();
        let thread = std::thread::Builder::new()
            .name("deskpal-progress".into())
            .spawn(move || {
                let Ok(hwnd) = create(status, false) else {
                    return;
                };
                let _ = tx.send(hwnd.0 as usize);
                let mut message = MSG::default();
                // SAFETY: antrean pesan thread ini.
                unsafe {
                    while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                        let _ = TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                }
            })
            .ok()?;
        let hwnd = rx.recv().ok()?;
        Some(Self {
            hwnd,
            thread: Some(thread),
        })
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        // SAFETY: hanya mengirim pesan ke jendela milik thread layar tunggu.
        let sent = unsafe {
            PostMessageW(
                Some(HWND(self.hwnd as *mut _)),
                CLOSE_NOW,
                WPARAM(0),
                LPARAM(0),
            )
        };
        if let Some(thread) = self.thread.take()
            && sent.is_ok()
        {
            let _ = thread.join();
        }
    }
}

fn paint(hwnd: HWND, status: &Status) {
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: pasangan BeginPaint/EndPaint; objek GDI lokal dikembalikan dan dihapus.
    unsafe {
        let scale = GetDpiForSystem() as f32 / 96.0;
        let px = |n: i32| (n as f32 * scale) as i32;
        let rect = |left: i32, top: i32, right: i32, bottom: i32| RECT {
            left: px(left),
            top: px(top),
            right: px(right),
            bottom: px(bottom),
        };
        let dc = BeginPaint(hwnd, &mut paint);
        let background = CreateSolidBrush(theme::PAPER);
        FillRect(dc, &rect(0, 0, WIDTH, HEIGHT), background);
        let _ = DeleteObject(background.into());
        theme::steps(dc, scale, px(32), px(28), 1);
        SetBkMode(dc, TRANSPARENT);
        let title = theme::font(px(24), 600);
        let body = theme::font(px(15), 400);
        let old = SelectObject(dc, title.into());
        SetTextColor(dc, theme::INK);
        theme::text(
            dc,
            &status.title,
            rect(24, 82, WIDTH - 24, 118),
            DT_CENTER | DT_SINGLELINE,
        );
        SelectObject(dc, body.into());
        SetTextColor(dc, theme::MUTED);
        theme::text(
            dc,
            status.detail,
            rect(48, 128, WIDTH - 48, 180),
            DT_CENTER | DT_WORDBREAK,
        );
        SelectObject(dc, old);
        let _ = DeleteObject(title.into());
        let _ = DeleteObject(body.into());
        // Bilah berjalan: tanda bahwa Deskpal masih bekerja.
        let track = rect(32, 204, WIDTH - 32, 210);
        theme::card(dc, &track, theme::LINE, theme::LINE, px(6));
        let span = WIDTH - 64 - 120;
        let step = (GetTickCount() / 6 % (span as u32 * 2)) as i32;
        let left = 32 + if step > span { span * 2 - step } else { step };
        let bar = rect(left, 204, left + 120, 210);
        theme::card(dc, &bar, theme::TEAL, theme::TEAL, px(6));
        let _ = EndPaint(hwnd, &paint);
    }
}

unsafe extern "system" fn progress_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: pointer dipasang `create` dan hanya dilepas pada WM_NCDESTROY.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut Status;
    // SAFETY: sama seperti di atas.
    if let Some(status) = unsafe { pointer.as_ref() } {
        match message {
            WM_PAINT => {
                paint(hwnd, status);
                return LRESULT(0);
            }
            WM_TIMER => {
                // SAFETY: jendela milik thread ini.
                let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
                return LRESULT(0);
            }
            CLOSE_NOW => {
                // SAFETY: jendela milik thread ini.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                    PostQuitMessage(0);
                }
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                // SAFETY: pesan terakhir jendela; pointer dari Box::into_raw.
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(pointer));
                }
            }
            _ => {}
        }
    }
    // SAFETY: penanganan default.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}
