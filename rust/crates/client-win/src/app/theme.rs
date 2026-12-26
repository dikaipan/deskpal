//! Nilai desain bersama (sama dengan `DeskpalTheme.kt` di HP) dan gambar dasarnya.

use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CreateFontW, CreatePen, CreateSolidBrush, DEFAULT_CHARSET, DRAW_TEXT_FORMAT,
    DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, HDC, HFONT, PS_SOLID, RoundRect,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::core::w;

pub(super) const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

pub(super) const PAPER: COLORREF = rgb(243, 246, 245);
pub(super) const PANEL: COLORREF = rgb(255, 255, 255);
pub(super) const INK: COLORREF = rgb(16, 35, 31);
pub(super) const MUTED: COLORREF = rgb(90, 107, 102);
pub(super) const LINE: COLORREF = rgb(226, 233, 230);
pub(super) const TEAL: COLORREF = rgb(11, 122, 106);
pub(super) const TEAL_DARK: COLORREF = rgb(8, 94, 82);
pub(super) const MINT: COLORREF = rgb(217, 242, 234);
pub(super) const NIGHT: COLORREF = rgb(12, 42, 37);
pub(super) const GLOW: COLORREF = rgb(123, 224, 195);
/// Tombol di atas latar gelap, saat diam dan saat diarahkan.
pub(super) const NIGHT_FACE: COLORREF = rgb(24, 62, 55);
pub(super) const NIGHT_EDGE: COLORREF = rgb(52, 104, 92);
pub(super) const DANGER: COLORREF = rgb(179, 38, 30);
pub(super) const AMBER: COLORREF = rgb(138, 83, 0);

/// Sudut (diameter untuk `RoundRect`, 96 DPI): kontrol 10, kartu 12.
pub(super) const CONTROL_DIAMETER: i32 = 20;
pub(super) const CARD_DIAMETER: i32 = 24;
pub(super) const FOCUS_DIAMETER: i32 = 14;

/// Bilah judul Windows 11 sewarna panel gelap; diabaikan Windows yang lebih lama.
pub(super) fn title_bar(hwnd: HWND) {
    for (attribute, color) in [
        (DWMWA_CAPTION_COLOR, NIGHT),
        (DWMWA_TEXT_COLOR, PANEL),
        (DWMWA_BORDER_COLOR, NIGHT),
    ] {
        // SAFETY: nilai COLORREF lokal dengan ukuran yang sesuai.
        let _ = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                attribute,
                (&raw const color).cast(),
                size_of::<COLORREF>() as u32,
            )
        };
    }
}

/// Font Segoe UI setinggi `pixels` (sudah diskalakan pemanggil); pemilik menghapusnya.
pub(super) fn font(pixels: i32, weight: i32) -> HFONT {
    // SAFETY: nama font konstan.
    unsafe {
        CreateFontW(
            -pixels,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            Default::default(),
            Default::default(),
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        )
    }
}

/// Persegi sudut bulat dengan isi dan garis tepi satu piksel.
pub(super) fn card(dc: HDC, rc: &RECT, fill: COLORREF, edge: COLORREF, radius: i32) {
    // SAFETY: objek GDI dibuat, dipakai, dikembalikan, dihapus di sini.
    unsafe {
        let brush = CreateSolidBrush(fill);
        let pen = CreatePen(PS_SOLID, 1, edge);
        let old_brush = SelectObject(dc, brush.into());
        let old_pen = SelectObject(dc, pen.into());
        let _ = RoundRect(dc, rc.left, rc.top, rc.right, rc.bottom, radius, radius);
        SelectObject(dc, old_brush);
        SelectObject(dc, old_pen);
        let _ = DeleteObject(brush.into());
        let _ = DeleteObject(pen.into());
    }
}

pub(super) fn text(dc: HDC, value: &str, mut rc: RECT, flags: DRAW_TEXT_FORMAT) {
    // DrawTextW bisa mengakses penunjuk buffer kosong.
    if value.is_empty() {
        return;
    }
    let mut wide: Vec<u16> = value.encode_utf16().collect();
    // SAFETY: buffer dan rect lokal.
    unsafe { DrawTextW(dc, &mut wide, &mut rc, flags) };
}

/// Urutan menyambungkan, sama di semua layar sebelum desktop tampil.
/// Penunjuk langkah mulai dari (`left`, `top`) piksel; `current` berbasis nol.
pub(super) fn steps(dc: HDC, scale: f32, left: i32, top: i32, current: usize) {
    let s = |n: i32| (n as f32 * scale) as i32;
    let font = font(s(14), 600);
    // SAFETY: font dipilih, dikembalikan, lalu dihapus di sini.
    let old = unsafe {
        SetBkMode(dc, TRANSPARENT);
        SelectObject(dc, font.into())
    };
    let ink = |color| {
        // SAFETY: atribut teks pada dc yang sama.
        unsafe { SetTextColor(dc, color) };
    };
    let mut x = left;
    let names = [
        crate::lang::tr("Pilih HP", "Phone"),
        crate::lang::tr("Hubungkan", "Connect"),
        crate::lang::tr("Mulai", "Start"),
    ];
    for (index, name) in names.iter().enumerate() {
        let active = index <= current;
        let circle = RECT {
            left: x,
            top,
            right: x + s(24),
            bottom: top + s(24),
        };
        let fill = if active { TEAL } else { LINE };
        card(dc, &circle, fill, fill, s(24));
        ink(if active { PANEL } else { MUTED });
        let mark = if index < current {
            "✓".to_owned()
        } else {
            (index + 1).to_string()
        };
        text(dc, &mark, circle, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        let label = RECT {
            left: x + s(32),
            top,
            right: x + s(116),
            bottom: top + s(24),
        };
        ink(if index == current { INK } else { MUTED });
        text(dc, name, label, DT_VCENTER | DT_SINGLELINE);
        if index + 1 < names.len() {
            let line = RECT {
                left: x + s(120),
                top: top + s(11),
                right: x + s(150),
                bottom: top + s(13),
            };
            let fill = if index < current { TEAL } else { LINE };
            card(dc, &line, fill, fill, 0);
        }
        x += s(162);
    }
    // SAFETY: pasangan SelectObject di atas.
    unsafe {
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
    }
}
