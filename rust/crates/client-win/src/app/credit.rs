//! "Developed by" di bawah pemilih HP, dengan logo GitHub yang membuka profil pengembang.

use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    BLACK_BRUSH, BeginPath, CloseFigure, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC,
    DeleteObject, EndPath, FillPath, GetStockObject, HALFTONE, HDC, MoveToEx, PolyBezierTo,
    SRCCOPY, SelectObject, SetStretchBltMode, StretchBlt, WHITE_BRUSH,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

use super::github_mark::{CURVES, START};

pub(super) const TEXT: &str = "Developed by Handika Juliansyah";
const URL: PCWSTR = w!("https://github.com/dikaipan/deskpal");

pub(super) fn open() {
    // SAFETY: semua teks statis; kegagalan membuka peramban tidak berakibat apa pun.
    unsafe { ShellExecuteW(None, w!("open"), URL, None, None, SW_SHOWNORMAL) };
}

/// Logo digambar empat kali lebih besar lalu diperkecil, karena GDI tidak menghaluskan tepi.
pub(super) fn mark(dc: HDC, left: i32, top: i32, size: i32, white: bool) {
    let big = size * 4;
    let point = |(x, y): (i32, i32)| POINT {
        x: x * big / 1600,
        y: y * big / 1600,
    };
    let curves: Vec<POINT> = CURVES.iter().map(|p| point(*p)).collect();
    let start = point(START);
    // SAFETY: DC dan bitmap sementara dibuat, dipakai, dan dihapus di sini.
    unsafe {
        let memory = CreateCompatibleDC(Some(dc));
        let bitmap = CreateCompatibleBitmap(dc, big, big);
        let old = SelectObject(memory, bitmap.into());
        // Latar disalin dulu supaya tepi yang diperkecil berbaur dengan warna di belakangnya.
        let _ = StretchBlt(
            memory,
            0,
            0,
            big,
            big,
            Some(dc),
            left,
            top,
            size,
            size,
            SRCCOPY,
        );
        let brush = SelectObject(
            memory,
            GetStockObject(if white { WHITE_BRUSH } else { BLACK_BRUSH }),
        );
        let _ = BeginPath(memory);
        let _ = MoveToEx(memory, start.x, start.y, None);
        let _ = PolyBezierTo(memory, &curves);
        let _ = CloseFigure(memory);
        let _ = EndPath(memory);
        let _ = FillPath(memory);
        SetStretchBltMode(dc, HALFTONE);
        let _ = StretchBlt(
            dc,
            left,
            top,
            size,
            size,
            Some(memory),
            0,
            0,
            big,
            big,
            SRCCOPY,
        );
        SelectObject(memory, brush);
        SelectObject(memory, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
    }
}

/// Posisi logo di dalam tombol; teksnya mulai setelah jarak 8.
pub(super) fn icon_rect(button: RECT, scale: f32) -> RECT {
    let s = |n: i32| (n as f32 * scale) as i32;
    let left = button.left + s(32);
    let top = button.top + (button.bottom - button.top - s(18)) / 2;
    RECT {
        left,
        top,
        right: left + s(18),
        bottom: top + s(18),
    }
}
