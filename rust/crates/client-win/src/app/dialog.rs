//! Dialog Deskpal: judul, penjelasan, kode besar bila ada, satu tombol utama dan satu lainnya.
//! Dipakai untuk mencocokkan kode pairing dan menjelaskan kegagalan.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, DeleteObject,
    EndPaint, FillRect, HFONT, InflateRect, PAINTSTRUCT, SelectObject, SetBkMode, SetTextColor,
    TRANSPARENT, UpdateWindow,
};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    BS_OWNERDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA,
    GetMessageW, GetSystemMetrics, GetWindowLongPtrW, HMENU, IDC_ARROW, IsDialogMessageW, IsWindow,
    LoadCursorW, LoadIconW, MSG, RegisterClassExW, SM_CXSCREEN, SM_CYSCREEN, SW_SHOWNORMAL,
    SetForegroundWindow, SetWindowLongPtrW, ShowWindow, TranslateMessage, WINDOW_STYLE, WM_CLOSE,
    WM_COMMAND, WM_DRAWITEM, WM_PAINT, WNDCLASSEXW, WS_CAPTION, WS_CHILD, WS_EX_APPWINDOW,
    WS_EX_TOPMOST, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::{Result, credit, instance, theme, win};
use crate::brand::PRODUCT_NAME;

const CLASS: PCWSTR = w!("DeskpalDialog");
const PRIMARY: usize = 1; // IDOK: Enter
const SECONDARY: usize = 2; // IDCANCEL: Esc
const EXTRA: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Answer {
    Primary,
    Secondary,
    /// Tautan kecil di bawah tombol.
    Extra,
}

pub(super) struct Content<'a> {
    /// Langkah menyambungkan yang sedang berjalan (basis nol), bila bagian dari alur itu.
    pub step: Option<usize>,
    pub title: &'a str,
    pub body: &'a str,
    /// Kode pairing, ditampilkan besar di bawah penjelasan.
    pub code: Option<&'a str>,
    pub primary: &'a str,
    pub secondary: &'a str,
}

struct State<'a> {
    content: &'a Content<'a>,
    scale: f32,
    /// 0 isi, 1 judul, 2 kode, 3 tombol.
    fonts: [HFONT; 4],
    answer: std::cell::Cell<Answer>,
    extra: Option<&'a str>,
}

impl State<'_> {
    fn s(&self, n: i32) -> i32 {
        (n as f32 * self.scale) as i32
    }

    fn rect(&self, left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left: self.s(left),
            top: self.s(top),
            right: self.s(right),
            bottom: self.s(bottom),
        }
    }

    /// Ruang tambahan untuk penunjuk langkah.
    fn offset(&self) -> i32 {
        if self.extra.is_some() {
            // Kepala berlogo pada ajakan dukungan.
            156
        } else if self.content.step.is_some() {
            44
        } else {
            0
        }
    }

    fn paint(&self, hwnd: HWND) {
        let mut paint = PAINTSTRUCT::default();
        // SAFETY: pasangan BeginPaint/EndPaint; font milik struct ini.
        unsafe {
            let dc = BeginPaint(hwnd, &mut paint);
            SetBkMode(dc, TRANSPARENT);
            if let Some(step) = self.content.step {
                theme::steps(dc, self.scale, self.s(32), self.s(24), step);
            }
            let top = self.offset();
            // Ajakan dukungan: logo GitHub di atas panel gelap, teksnya di tengah.
            let mut align = DT_SINGLELINE;
            let mut wrap = DT_WORDBREAK;
            if self.extra.is_some() {
                let head = self.rect(32, 24, 528, 164);
                theme::card(dc, &head, theme::NIGHT, theme::NIGHT, self.s(28));
                credit::mark(dc, self.s(236), self.s(50), self.s(88), true);
                align |= DT_CENTER;
                wrap |= DT_CENTER;
            }
            SetTextColor(dc, theme::INK);
            let old = SelectObject(dc, self.fonts[1].into());
            theme::text(
                dc,
                self.content.title,
                self.rect(32, 26 + top, 528, 66 + top),
                align,
            );
            SelectObject(dc, self.fonts[0].into());
            SetTextColor(dc, theme::MUTED);
            let bottom = if self.content.code.is_some() {
                150
            } else {
                290
            };
            theme::text(
                dc,
                self.content.body,
                self.rect(32, 76 + top, 528, bottom + top),
                wrap,
            );
            if let Some(code) = self.content.code {
                let rc = self.rect(32, 164 + top, 528, 270 + top);
                theme::card(dc, &rc, theme::MINT, theme::MINT, self.s(22));
                SelectObject(dc, self.fonts[2].into());
                SetTextColor(dc, theme::INK);
                theme::text(dc, code, rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            }
            SelectObject(dc, old);
            let _ = EndPaint(hwnd, &paint);
        }
    }

    /// Pilihan ketiga digambar sebagai teks, supaya tidak bersaing dengan dua tombol.
    fn link(&self, d: &DRAWITEMSTRUCT) {
        // SAFETY: dc dan rect dari WM_DRAWITEM; kuas dan font dikembalikan.
        unsafe {
            let background = CreateSolidBrush(theme::PAPER);
            FillRect(d.hDC, &d.rcItem, background);
            let _ = DeleteObject(background.into());
            SetBkMode(d.hDC, TRANSPARENT);
            let focused = d.itemState.0 & ODS_FOCUS.0 != 0;
            SetTextColor(d.hDC, if focused { theme::TEAL } else { theme::MUTED });
            let old = SelectObject(d.hDC, self.fonts[0].into());
            theme::text(
                d.hDC,
                self.extra.unwrap_or_default(),
                d.rcItem,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            SelectObject(d.hDC, old);
        }
    }

    fn button(&self, d: &DRAWITEMSTRUCT) {
        if d.CtlID as usize == EXTRA {
            self.link(d);
            return;
        }
        let primary = d.CtlID as usize == PRIMARY;
        let pressed = d.itemState.0 & ODS_SELECTED.0 != 0;
        let (fill, ink) = match (primary, pressed) {
            (true, false) => (theme::TEAL, theme::PANEL),
            (true, true) => (theme::TEAL_DARK, theme::PANEL),
            (false, false) => (theme::PANEL, theme::INK),
            (false, true) => (theme::MINT, theme::INK),
        };
        // SAFETY: dc dan rect dari WM_DRAWITEM; font lama dikembalikan.
        unsafe {
            let background = CreateSolidBrush(theme::PAPER);
            FillRect(d.hDC, &d.rcItem, background);
            let _ = DeleteObject(background.into());
            let edge = if primary { fill } else { theme::LINE };
            theme::card(
                d.hDC,
                &d.rcItem,
                fill,
                edge,
                self.s(theme::CONTROL_DIAMETER),
            );
            SetBkMode(d.hDC, TRANSPARENT);
            SetTextColor(d.hDC, ink);
            let old = SelectObject(d.hDC, self.fonts[3].into());
            let label = if primary {
                self.content.primary
            } else {
                self.content.secondary
            };
            theme::text(
                d.hDC,
                label,
                d.rcItem,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            if d.itemState.0 & ODS_FOCUS.0 != 0 {
                let mut focus = d.rcItem;
                let _ = InflateRect(&mut focus, -self.s(4), -self.s(4));
                theme::card(d.hDC, &focus, fill, ink, self.s(theme::FOCUS_DIAMETER));
                theme::text(
                    d.hDC,
                    label,
                    d.rcItem,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
            SelectObject(d.hDC, old);
        }
    }
}

unsafe extern "system" fn dialog_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: pointer dipasang `show` dan jendela dihancurkan sebelum State dilepas.
    let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const State).as_ref() };
    if let Some(state) = state {
        match message {
            WM_PAINT => {
                state.paint(hwnd);
                return LRESULT(0);
            }
            WM_DRAWITEM => {
                // SAFETY: lparam WM_DRAWITEM menunjuk DRAWITEMSTRUCT.
                state.button(unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) });
                return LRESULT(1);
            }
            // Tanpa PostQuitMessage: dialog bisa muncul di tengah loop pesan lain.
            WM_COMMAND | WM_CLOSE => {
                // Menutup jendela sama dengan pilihan kedua.
                let id = if message == WM_COMMAND {
                    wparam.0 & 0xFFFF
                } else {
                    SECONDARY
                };
                state.answer.set(match id {
                    PRIMARY => Answer::Primary,
                    EXTRA => Answer::Extra,
                    _ => Answer::Secondary,
                });
                // SAFETY: jendela milik thread ini.
                let _ = unsafe { DestroyWindow(hwnd) };
                return LRESULT(0);
            }
            _ => {}
        }
    }
    // SAFETY: penanganan default.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

/// Menampilkan dialog sampai dijawab; `true` = tombol utama.
pub(super) fn show(content: &Content) -> Result<bool> {
    Ok(ask(content, None)? == Answer::Primary)
}

/// Seperti [`show`], dengan tautan pilihan ketiga bila `extra` diisi.
pub(super) fn ask(content: &Content, extra: Option<&str>) -> Result<Answer> {
    // SAFETY: tanpa prasyarat.
    let scale = unsafe { GetDpiForSystem() } as f32 / 96.0;
    let px = |n: i32| (n as f32 * scale) as i32;
    let state = State {
        content,
        scale,
        fonts: [
            theme::font(px(17), 400),
            theme::font(px(26), 600),
            theme::font(px(52), 600),
            theme::font(px(16), 600),
        ],
        answer: Answer::Secondary.into(),
        extra,
    };
    // SAFETY: kelas dan jendela dibuat di thread ini; `state` hidup sampai jendela hancur.
    let result = unsafe {
        let background = CreateSolidBrush(theme::PAPER);
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(dialog_proc),
            hInstance: instance(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(Some(instance()), PCWSTR(std::ptr::without_provenance(1)))
                .unwrap_or_default(),
            hbrBackground: background,
            lpszClassName: CLASS,
            ..Default::default()
        };
        // Pendaftaran kedua gagal tanpa akibat; kuas pertama tetap dipakai kelas.
        if RegisterClassExW(&class) == 0 {
            let _ = DeleteObject(background.into());
        }
        let more = if extra.is_some() { 36 } else { 0 };
        // Ajakan dukungan teksnya pendek: tombolnya dinaikkan.
        let lift = if extra.is_some() { 130 } else { 0 };
        let (width, height) = (px(576), px(430 + state.offset() + more - lift));
        CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_TOPMOST,
            CLASS,
            &HSTRING::from(PRODUCT_NAME),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
            (GetSystemMetrics(SM_CXSCREEN) - width) / 2,
            (GetSystemMetrics(SM_CYSCREEN) - height) / 2,
            width,
            height,
            None,
            None,
            Some(instance()),
            None,
        )
        .map_err(win("CreateWindowEx"))
        .map(|hwnd| {
            theme::title_bar(hwnd);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, std::ptr::from_ref(&state) as isize);
            let mut focus = None;
            for (id, x, w) in [(SECONDARY, 32, 236), (PRIMARY, 292, 236)] {
                let button = CreateWindowExW(
                    Default::default(),
                    w!("BUTTON"),
                    w!(""),
                    WINDOW_STYLE(WS_TABSTOP.0 | BS_OWNERDRAW as u32) | WS_CHILD | WS_VISIBLE,
                    px(x),
                    px(318 + state.offset() - lift),
                    px(w),
                    px(48),
                    Some(hwnd),
                    Some(HMENU(std::ptr::without_provenance_mut(id))),
                    Some(instance()),
                    None,
                );
                focus = button.ok();
            }
            if extra.is_some() {
                let _ = CreateWindowExW(
                    Default::default(),
                    w!("BUTTON"),
                    w!(""),
                    WINDOW_STYLE(WS_TABSTOP.0 | BS_OWNERDRAW as u32) | WS_CHILD | WS_VISIBLE,
                    px(148),
                    px(376 + state.offset() - lift),
                    px(264),
                    px(32),
                    Some(hwnd),
                    Some(HMENU(std::ptr::without_provenance_mut(EXTRA))),
                    Some(instance()),
                    None,
                );
            }
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(hwnd);
            let _ = UpdateWindow(hwnd);
            let _ = SetFocus(focus);
            let mut message = MSG::default();
            while IsWindow(Some(hwnd)).as_bool() && GetMessageW(&mut message, None, 0, 0).0 > 0 {
                if !IsDialogMessageW(hwnd, &message).as_bool() {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            state.answer.get()
        })
    };
    for font in state.fonts {
        // SAFETY: jendela sudah hancur.
        let _ = unsafe { DeleteObject(font.into()) };
    }
    result
}
