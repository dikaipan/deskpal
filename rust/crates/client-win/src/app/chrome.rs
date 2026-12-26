//! Bilah navigasi (Kembali / Beranda / Aplikasi / Putar) dan bilah atas saat layar penuh.

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteObject, FillRect,
    GetMonitorInfoW, HDC, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_SELECTED};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    BS_OWNERDRAW, CreateWindowExW, DefWindowProcW, GWLP_USERDATA, GetClientRect, GetWindowLongPtrW,
    GetWindowRect, HMENU, HWND_TOPMOST, IsWindowVisible, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SetWindowLongPtrW, SetWindowPos, WINDOW_STYLE, WM_COMMAND, WM_DRAWITEM, WM_ERASEBKGND,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WS_CHILD, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::{Result, app_from, instance, rail, register_class, theme, win};

/// Jarak rel dari jendela pada 96 DPI.
const NAV_GAP: i32 = 8;
const WM_MOUSELEAVE: u32 = 0x02A3;

thread_local! {
    /// Tombol rel di bawah kursor dan tombol yang sedang ditekan.
    static RAIL: Cell<(Option<usize>, Option<usize>)> = const { Cell::new((None, None)) };
}
pub(super) const BAR_WIDTH: i32 = 420;
pub(super) const BAR_HEIGHT: i32 = 40;

const BAR_WINDOWED: usize = 1;
const BAR_MINIMIZE: usize = 2;
const BAR_CLOSE: usize = 3;

const NAV_CLASS: PCWSTR = w!("DeskpalNavigationBar");
const BAR_CLASS: PCWSTR = w!("DeskpalFullscreenBar");

/// Menskalakan ukuran 96 DPI ke DPI jendela.
fn scaled(hwnd: HWND, value: i32) -> i32 {
    // SAFETY: hanya membaca DPI; 0 bila jendela tidak valid.
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96) as i32;
    value * dpi / 96
}

/// Lebar di kanan jendela layar penuh yang disisakan untuk bilah navigasi.
pub(super) fn navigation_reserve(owner: HWND) -> i32 {
    scaled(owner, rail::WIDTH + NAV_GAP)
}

fn fill(dc: HDC, rc: &RECT, color: COLORREF) {
    // SAFETY: brush dibuat, dipakai, lalu dihapus di sini.
    unsafe {
        let brush = CreateSolidBrush(color);
        FillRect(dc, rc, brush);
        let _ = DeleteObject(brush.into());
    }
}

/// Tombol bilah layar penuh: sudut 10, menyala saat diarahkan; crate::lang::tr("Tutup", "Close") merah saat diarahkan.
fn draw_bar_button(item: &DRAWITEMSTRUCT) {
    let button = item.hwndItem;
    let pressed = item.itemState.0 & ODS_SELECTED.0 != 0;
    // SAFETY: nilai diisi `hover_proc`.
    let hot = pressed || unsafe { GetWindowLongPtrW(button, GWLP_USERDATA) } != 0;
    let rc = item.rcItem;
    fill(item.hDC, &rc, theme::NIGHT);
    let (color, label) = match item.CtlID as usize {
        BAR_WINDOWED => (theme::TEAL, crate::lang::tr("Mode jendela", "Window mode")),
        BAR_MINIMIZE => (theme::TEAL, crate::lang::tr("Kecilkan", "Minimize")),
        _ => (theme::DANGER, crate::lang::tr("Tutup", "Close")),
    };
    let face = if hot { color } else { theme::NIGHT_FACE };
    let radius = scaled(button, theme::CONTROL_DIAMETER);
    theme::card(item.hDC, &rc, face, theme::NIGHT_EDGE, radius);
    let font = theme::font(scaled(button, 13), 600);
    // SAFETY: font dipilih lalu dikembalikan dan dihapus.
    unsafe {
        SetBkMode(item.hDC, TRANSPARENT);
        SetTextColor(item.hDC, theme::PANEL);
        let old = SelectObject(item.hDC, font.into());
        theme::text(item.hDC, label, rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(item.hDC, old);
        let _ = DeleteObject(font.into());
    }
}

/// Menandai tombol yang sedang berada di bawah kursor (tombol owner-draw tidak melakukannya).
unsafe extern "system" fn hover_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: hwnd adalah tombol yang di-subclass, hidup selama pesan.
    unsafe {
        let hovered = GetWindowLongPtrW(hwnd, GWLP_USERDATA) != 0;
        if (msg == WM_MOUSEMOVE && !hovered) || (msg == WM_MOUSELEAVE && hovered) {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, isize::from(msg == WM_MOUSEMOVE));
            if msg == WM_MOUSEMOVE {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut track);
            }
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }
}

fn erase(hwnd: HWND, dc: WPARAM) -> LRESULT {
    let mut rc = RECT::default();
    // SAFETY: hwnd hidup selama window procedure.
    let _ = unsafe { GetClientRect(hwnd, &mut rc) };
    fill(HDC(dc.0 as *mut _), &rc, theme::NIGHT);
    LRESULT(1)
}

/// Menggambar rel sesuai keadaan sekarang, di `at` atau di tempatnya.
fn paint_rail(hwnd: HWND, at: Option<POINT>) {
    let (hover, down) = RAIL.get();
    rail::paint(
        hwnd,
        at,
        scaled(hwnd, rail::WIDTH),
        scaled(hwnd, rail::ITEM),
        hover,
        down.is_some() && down == hover,
    );
}

/// Tombol di bawah posisi kursor dari `lParam` (koordinat klien).
fn rail_item(hwnd: HWND, lparam: LPARAM) -> Option<usize> {
    let x = i32::from(lparam.0 as u16 as i16);
    let y = i32::from((lparam.0 >> 16) as u16 as i16);
    let (width, item) = (scaled(hwnd, rail::WIDTH), scaled(hwnd, rail::ITEM).max(1));
    ((0..width).contains(&x) && y >= 0)
        .then(|| (y / item) as usize)
        .filter(|&index| index < rail::ITEMS)
}

unsafe extern "system" fn nav_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let (hover, down) = RAIL.get();
    match msg {
        WM_MOUSEMOVE => {
            let now = rail_item(hwnd, lparam);
            if now != hover {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                // SAFETY: struktur lokal; hwnd hidup selama pesan.
                let _ = unsafe { TrackMouseEvent(&mut track) };
                RAIL.set((now, down));
                paint_rail(hwnd, None);
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            RAIL.set((None, None));
            paint_rail(hwnd, None);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let now = rail_item(hwnd, lparam);
            RAIL.set((now, now));
            paint_rail(hwnd, None);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let now = rail_item(hwnd, lparam);
            RAIL.set((now, None));
            paint_rail(hwnd, None);
            if let (Some(index), Some(app)) = (now.filter(|_| now == down), app_from(hwnd)) {
                match index {
                    0 => app.press_back(),
                    1 => app.show_desktop(false),
                    2 => app.show_desktop(true),
                    _ => app.rotate_window(),
                }
            }
            LRESULT(0)
        }
        // SAFETY: diteruskan apa adanya.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe extern "system" fn bar_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_DRAWITEM => {
            // SAFETY: untuk WM_DRAWITEM, lParam menunjuk DRAWITEMSTRUCT yang valid.
            draw_bar_button(unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) });
            LRESULT(1)
        }
        WM_COMMAND => {
            if let Some(app) = app_from(hwnd) {
                app.hide(hwnd);
                match wparam.0 & 0xFFFF {
                    BAR_WINDOWED => app.toggle_fullscreen(),
                    BAR_MINIMIZE => app.minimize(),
                    BAR_CLOSE => app.close(),
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => erase(hwnd, wparam),
        // SAFETY: diteruskan apa adanya.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn button(
    parent: HWND,
    label: PCWSTR,
    style: i32,
    rc: (i32, i32, i32, i32),
    id: usize,
) -> Result<HWND> {
    // SAFETY: kelas BUTTON bawaan; parent jendela milik thread ini.
    unsafe {
        CreateWindowExW(
            Default::default(),
            w!("BUTTON"),
            label,
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style as u32),
            rc.0,
            rc.1,
            rc.2,
            rc.3,
            Some(parent),
            Some(HMENU(id as *mut _)),
            Some(instance()),
            None,
        )
    }
    .map_err(win("CreateWindowExW(BUTTON)"))
}

fn popup(
    owner: HWND,
    class: PCWSTR,
    ex: windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE,
    size: (i32, i32),
) -> Result<HWND> {
    // SAFETY: kelas sudah didaftarkan; owner jendela utama.
    unsafe {
        CreateWindowExW(
            ex,
            class,
            w!(""),
            WS_POPUP,
            0,
            0,
            size.0,
            size.1,
            Some(owner),
            None,
            Some(instance()),
            None,
        )
    }
    .map_err(win("CreateWindowExW"))
}

pub(super) fn create_navigation_bar(owner: HWND) -> Result<HWND> {
    register_class(NAV_CLASS, nav_proc);
    popup(
        owner,
        NAV_CLASS,
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED,
        (
            scaled(owner, rail::WIDTH),
            scaled(owner, rail::ITEM) * rail::ITEMS as i32,
        ),
    )
}

/// Menempelkan bilah navigasi di kanan jendela (di kiri bila tidak muat).
pub(super) fn layout_navigation_bar(owner: HWND, nav: HWND) {
    if nav.is_invalid() {
        return;
    }
    // SAFETY: struktur keluaran valid; jendela milik thread ini.
    unsafe {
        let mut rc = RECT::default();
        let _ = GetWindowRect(owner, &mut rc);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(
            MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST),
            &mut info,
        );
        let s = |v: i32| scaled(owner, v);
        let (width, height) = (s(rail::WIDTH), s(rail::ITEM) * rail::ITEMS as i32);
        let y = rc.top + (rc.bottom - rc.top - height) / 2;
        let mut x = rc.right + s(NAV_GAP);
        if x + width > info.rcMonitor.right {
            x = rc.left - width - s(NAV_GAP);
        }
        paint_rail(nav, Some(POINT { x, y }));
        let show = if IsWindowVisible(nav).as_bool() {
            SWP_SHOWWINDOW
        } else {
            Default::default()
        };
        let _ = SetWindowPos(
            nav,
            Some(HWND_TOPMOST),
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | show,
        );
    }
}

pub(super) fn create_fullscreen_bar(owner: HWND) -> Result<HWND> {
    register_class(BAR_CLASS, bar_proc);
    let bar = popup(
        owner,
        BAR_CLASS,
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        (BAR_WIDTH, BAR_HEIGHT),
    )?;
    let width = (BAR_WIDTH - 16) / 3;
    let windowed = HSTRING::from(crate::lang::tr("Mode jendela", "Window mode"));
    let close = HSTRING::from(crate::lang::tr("Tutup", "Close"));
    for (i, (label, id)) in [
        (PCWSTR(windowed.as_ptr()), BAR_WINDOWED),
        (w!("Minimize"), BAR_MINIMIZE),
        (PCWSTR(close.as_ptr()), BAR_CLOSE),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 6 + i as i32 * (width + 2);
        let control = button(bar, label, BS_OWNERDRAW, (x, 5, width, BAR_HEIGHT - 10), id)?;
        // SAFETY: subclass hanya untuk tombol milik thread ini; hilang bersama tombolnya.
        let _ = unsafe { SetWindowSubclass(control, Some(hover_proc), 1, 0) };
    }
    Ok(bar)
}
