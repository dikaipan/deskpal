//! Jalur video sungguhan tanpa HP: encode (Windows) -> `H264Decoder` -> `Renderer`.
//! Membutuhkan GPU dengan DXVA.

use link_proto::VideoKind;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::w;

use super::test_encoder::{BLACK_LUMA, TestEncoder, WHITE_LUMA};
use super::{DecodedFrame, H264Decoder, ProbeReader, Renderer, create_device};
use crate::link::{VideoPacket, now_us};

#[test]
fn decodes_and_renders_1080p_with_correct_colors() {
    let mut encoder = TestEncoder::new(1920, 1080);
    let (device, context) = create_device().unwrap();
    let mut decoder = H264Decoder::new(&device).unwrap();
    let reader = ProbeReader::new(&device, &context).unwrap();
    // Jendela tersembunyi 640×480: gambar 16:9 di-letterbox menjadi 640×360 di tengah.
    // SAFETY: kelas STATIC bawaan; dihancurkan di akhir tes.
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("STATIC"),
            w!(""),
            WS_POPUP,
            0,
            0,
            640,
            480,
            None,
            None,
            None,
            None,
        )
    }
    .unwrap();
    let mut renderer = Renderer::new(hwnd, &device, &context).unwrap();

    for (luma, gray) in [(WHITE_LUMA, 255u8), (BLACK_LUMA, 0u8)] {
        let mut frames: Vec<DecodedFrame> = Vec::new();
        let mut fed = 0;
        for _ in 0..8 {
            for (data, keyframe) in encoder.encode(luma) {
                fed += 1;
                let packet = VideoPacket {
                    kind: VideoKind::Frame,
                    keyframe,
                    pts_us: fed * 16_667,
                    received_us: now_us(),
                    data,
                };
                decoder
                    .decode(&packet, &mut |f| {
                        // Simpan hanya yang terbaru: kumpulan tekstur dekoder terbatas.
                        frames.clear();
                        frames.push(f);
                    })
                    .unwrap();
            }
        }
        let frame = frames.pop().expect("dekoder mengeluarkan gambar");
        assert_eq!(
            (frame.width, frame.height),
            (1920, 1080),
            "1088 harus dipotong"
        );
        let measured = reader.luma(&frame).unwrap();
        assert!(
            (measured - i32::from(luma)).abs() <= 3,
            "luma kotak probe {measured}, harapan {luma}"
        );
        let [center, bar] = renderer.compose_and_read(Some(&frame), "", [(320, 240), (320, 20)]);
        assert!(
            center[..3].iter().all(|c| c.abs_diff(gray) <= 4),
            "piksel tengah {center:?}, harapan {gray}"
        );
        assert_eq!(bar[..3], [0, 0, 0], "bilah letterbox hitam");
    }
    // Ubah ukuran lalu gambar lagi (tanpa frame: hitam + teks overlay).
    renderer.resize(800, 450).unwrap();
    let [corner] = renderer.compose_and_read(None, "statistik", [(700, 400)]);
    assert_eq!(corner[..3], [0, 0, 0]);
    renderer.present(None, "statistik");

    drop(renderer);
    // SAFETY: jendela dibuat di atas.
    unsafe { DestroyWindow(hwnd) }.unwrap();
}
