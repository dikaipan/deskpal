//! Gambar rel navigasi: hanya ikon berwarna, tanpa latar. Jendela berlapis dengan alfa per piksel;
//! piksel kosong diberi alfa 1 (tak terlihat) supaya seluruh tombol tetap bisa diklik.

use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};

/// Ukuran pada 96 DPI.
pub(super) const WIDTH: i32 = 48;
pub(super) const ITEM: i32 = 52;
pub(super) const ITEMS: usize = 4;

/// Toska yang terbaca di wallpaper gelap maupun terang.
const INK: [u8; 3] = [22, 160, 137];

type Line = &'static [(f32, f32)];

/// Ikon garis dalam viewBox 24×24: Kembali, Beranda (lingkaran, lihat `distance`), Aplikasi,
/// Putar (panah melingkar).
const BACK: &[Line] = &[&[(17., 4.), (6., 12.), (17., 20.), (17., 4.)]];
const APPS: &[Line] = &[
    &[(3., 3.), (10., 3.), (10., 10.), (3., 10.), (3., 3.)],
    &[(14., 3.), (21., 3.), (21., 10.), (14., 10.), (14., 3.)],
    &[(3., 14.), (10., 14.), (10., 21.), (3., 21.), (3., 14.)],
    &[(14., 14.), (21., 14.), (21., 21.), (14., 21.), (14., 14.)],
];

const ROTATE: &[Line] = &[
    &[
        (19., 8.),
        (15.5, 4.8),
        (11., 4.),
        (6.8, 6.),
        (4.4, 9.8),
        (4.4, 14.2),
        (6.8, 18.),
        (11., 20.),
        (15.5, 19.2),
        (19., 16.),
    ],
    &[(19.5, 3.), (19., 8.), (14., 8.)],
];

/// Jarak titik (koordinat viewBox) ke garis ikon ke-`item`.
fn distance(item: usize, x: f32, y: f32) -> f32 {
    if item == 1 {
        return ((x - 12.).hypot(y - 12.) - 8.5).abs();
    }
    let lines = match item {
        0 => BACK,
        2 => APPS,
        _ => ROTATE,
    };
    lines
        .iter()
        .flat_map(|line| line.windows(2))
        .map(|pair| {
            let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
            let (dx, dy) = (bx - ax, by - ay);
            let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
            (x - ax - t * dx).hypot(y - ay - t * dy)
        })
        .fold(f32::MAX, f32::min)
}

/// Piksel BGRA pra-kali, baris atas dulu. `hover` menyorot satu tombol; `pressed` menebalkannya.
fn pixels(width: i32, item_height: i32, hover: Option<usize>, pressed: bool) -> Vec<u32> {
    let scale = width as f32 / WIDTH as f32;
    let icon = 22. * scale; // sisi ikon
    let unit = icon / 24.;
    let half_stroke = scale; // tebal 2 px pada 96 DPI
    let mut out = Vec::with_capacity((width * item_height) as usize * ITEMS);
    for item in 0..ITEMS {
        for py in 0..item_height {
            for px in 0..width {
                let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
                let (cx, cy) = (width as f32 / 2., item_height as f32 / 2.);
                let line = distance(
                    item,
                    (x - cx + icon / 2.) / unit,
                    (y - cy + icon / 2.) / unit,
                ) * unit;
                let ink = (half_stroke + 0.5 - line).clamp(0., 1.);
                let disc = if hover == Some(item) {
                    let edge = (22. * scale + 0.5 - (x - cx).hypot(y - cy)).clamp(0., 1.);
                    edge * if pressed { 0.42 } else { 0.22 }
                } else {
                    0.
                };
                let alpha = ((ink + disc * (1. - ink)) * 255.).round().max(1.) as u32;
                let channel = |v: u8| u32::from(v) * alpha / 255;
                out.push(
                    alpha << 24 | channel(INK[0]) << 16 | channel(INK[1]) << 8 | channel(INK[2]),
                );
            }
        }
    }
    out
}

/// Menggambar ulang jendela rel di `at` (atau di tempatnya bila `None`).
pub(super) fn paint(
    hwnd: HWND,
    at: Option<POINT>,
    width: i32,
    item_height: i32,
    hover: Option<usize>,
    pressed: bool,
) {
    let size = SIZE {
        cx: width,
        cy: item_height * ITEMS as i32,
    };
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size.cx,
            biHeight: -size.cy,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let data = pixels(width, item_height, hover, pressed);
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    // SAFETY: DIB seukuran `data`; semua objek GDI dibuat, dipakai, dan dihapus di sini.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        if let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            std::ptr::copy_nonoverlapping(data.as_ptr(), bits.cast::<u32>(), data.len());
            let old = SelectObject(dc, bitmap.into());
            let _ = UpdateLayeredWindow(
                hwnd,
                None,
                at.as_ref().map(std::ptr::from_ref),
                Some(&size),
                Some(dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
        }
        let _ = DeleteDC(dc);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_is_clickable_but_invisible_and_hover_adds_a_disc() {
        let plain = pixels(48, 52, None, false);
        assert_eq!(plain.len(), 48 * 52 * ITEMS);
        assert!(plain.iter().all(|p| p >> 24 >= 1));
        assert_eq!(plain[0] >> 24, 1);
        assert!(plain.iter().any(|p| p >> 24 == 255));
        let hovered = pixels(48, 52, Some(1), false);
        let centre = 52 * 48 + 26 * 48 + 24;
        assert_eq!(plain[centre] >> 24, 1);
        assert!(hovered[centre] >> 24 > 40);
    }
}
