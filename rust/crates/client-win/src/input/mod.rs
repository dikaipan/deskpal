//! Input laptop -> Deskpal Link (M4). Logikanya murni (tanpa Win32) agar dapat diuji.

mod forwarder;
pub mod keymap;

pub use forwarder::{Action, Forwarder, KeyInput, Modifiers, button};

/// Posisi gambar di dalam jendela (letterbox): rasio gambar dipertahankan, sisanya hitam.
/// Dipakai renderer dan pemetaan mouse sehingga keduanya selalu sama.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Letterbox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    scale: f64,
}

impl Letterbox {
    /// `None` bila salah satu ukuran nol.
    pub fn new(client: (i32, i32), video: (u32, u32)) -> Option<Self> {
        let (cw, ch) = (f64::from(client.0), f64::from(client.1));
        let (vw, vh) = (f64::from(video.0), f64::from(video.1));
        if cw <= 0.0 || ch <= 0.0 || vw <= 0.0 || vh <= 0.0 {
            return None;
        }
        let scale = (cw / vw).min(ch / vh);
        let (width, height) = (vw * scale, vh * scale);
        Some(Self {
            x: (cw - width) / 2.0,
            y: (ch - height) / 2.0,
            width,
            height,
            scale,
        })
    }

    /// Titik jendela -> piksel video. `.1` = titik berada di dalam gambar; koordinat di luar
    /// gambar dijepit ke tepi.
    pub fn map(&self, px: i32, py: i32, video: (u32, u32)) -> ((u16, u16), bool) {
        let vx = (f64::from(px) - self.x) / self.scale;
        let vy = (f64::from(py) - self.y) / self.scale;
        let (vw, vh) = (f64::from(video.0), f64::from(video.1));
        let inside = vx >= 0.0 && vy >= 0.0 && vx < vw && vy < vh;
        let clamp = |v: f64, max: f64| v.clamp(0.0, (max - 1.0).max(0.0)) as u16;
        ((clamp(vx, vw), clamp(vy, vh)), inside)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letterbox_maps_window_to_video() {
        // Jendela lebih lebar dari gambar: bilah hitam kiri-kanan.
        let lb = Letterbox::new((2000, 1000), (1920, 1080)).unwrap();
        assert!((lb.height - 1000.0).abs() < 1e-9 && lb.x > 0.0 && lb.y == 0.0);
        let (point, inside) = lb.map(1000, 500, (1920, 1080));
        assert!(inside);
        assert_eq!(point, (960, 540));
        let (point, inside) = lb.map(0, 0, (1920, 1080));
        assert!(!inside, "bilah hitam bukan bagian layar HP");
        assert_eq!(point, (0, 0));
        assert_eq!(lb.map(5000, 5000, (1920, 1080)).0, (1919, 1079));
        assert_eq!(Letterbox::new((0, 100), (1920, 1080)), None);
    }
}
