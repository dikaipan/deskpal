//! Ujung ke ujung tanpa HP: aplikasi jendela sungguhan lawan HP tiruan (TLS 1.3, pairing, video
//! H.264 dari encoder Windows, pola uji latensi). Memunculkan jendela beberapa detik, jadi
//! dijalankan hanya bila diminta: `cargo test -p client-win e2e -- --ignored`.
//! Memakai kunci dan folder sementara; identitas asli tidak disentuh.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use link_proto::{
    Attach, AudioConfig, AudioHeader, AudioKind, FrameHeader, Message, Stream, VideoHeader,
    VideoKind, Welcome, capability, decode_frame_header, hello_flag, pair_result,
};
use link_security::{pairing_commitment, random_bytes, sha256, to_hex};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetClientRect, GetWindowThreadProcessId, PostMessageW, WM_CHAR, WM_LBUTTONDOWN,
    WM_LBUTTONUP,
};
use windows::core::w;

use super::{AppOptions, run};
use crate::cert::ClientCert;
use crate::tls::{TlsStream, server};
use crate::video::test_encoder::{BLACK_LUMA, TestEncoder, WHITE_LUMA};

fn read_message(s: &mut TlsStream) -> Option<Message> {
    let mut header = [0u8; FrameHeader::SIZE];
    s.read_exact(&mut header).ok()?;
    let FrameHeader { msg_type, length } = decode_frame_header(&header).ok()?;
    let mut payload = vec![0u8; length as usize];
    s.read_exact(&mut payload).ok()?;
    Message::decode(msg_type, &payload).ok()
}

fn serve_control(
    mut s: TlsStream,
    host_fp: [u8; 32],
    luma: &AtomicU8,
    input: &Sender<Message>,
    start: Instant,
) {
    let mut w = s.writer();
    let mut send = |m: Message| w.write_all(&m.encode().unwrap()).unwrap();
    let client_fp = sha256(&[s.peer_certificate()]).unwrap();
    let Some(Message::Hello(_)) = read_message(&mut s) else {
        panic!("HELLO diharapkan")
    };
    let nonce: [u8; 32] = random_bytes().unwrap();
    send(Message::PairingRequired {
        phone_name: "HP Tiruan".into(),
        commitment: pairing_commitment(&host_fp, &client_fp, &nonce).unwrap(),
    });
    let Some(Message::PairNonce(_)) = read_message(&mut s) else {
        panic!("PAIR_NONCE diharapkan")
    };
    send(Message::PairReveal(nonce));
    let Some(Message::PairConfirm { same: true }) = read_message(&mut s) else {
        panic!("PAIR_CONFIRM diharapkan")
    };
    send(Message::PairResult(pair_result::TRUSTED));
    send(Message::Welcome(Welcome {
        session_id: 9,
        width: 1920,
        height: 1080,
        dpi: 240,
        codec: link_proto::CODEC_H264,
        host_time_us: 1,
        fps: Some(60),
        capabilities: Some(capability::RESUME),
    }));
    while let Some(m) = read_message(&mut s) {
        match m {
            Message::Ping {
                seq,
                client_time_us,
            } => send(Message::Pong {
                seq,
                client_time_us,
                host_time_us: start.elapsed().as_micros() as u64 + 1,
            }),
            Message::ProbeClick { probe_id, .. } => {
                // Pola uji: kotak (di sini seluruh layar) berbalik hitam <-> putih.
                let next = if luma.load(Ordering::SeqCst) == BLACK_LUMA {
                    WHITE_LUMA
                } else {
                    BLACK_LUMA
                };
                luma.store(next, Ordering::SeqCst);
                send(Message::ProbeAck {
                    probe_id,
                    host_time_us: start.elapsed().as_micros() as u64 + 1,
                });
            }
            Message::Goodbye => break,
            m @ (Message::Mouse(_) | Message::Text(_) | Message::Key(_)) => {
                let _ = input.send(m);
            }
            _ => {}
        }
    }
}

fn serve_video(mut s: TlsStream, luma: &AtomicU8, stop: &AtomicBool, start: Instant) {
    let mut w = s.writer();
    let mut attach = [0u8; Attach::SIZE];
    s.read_exact(&mut attach).unwrap();
    let mut encoder = TestEncoder::new(1920, 1080);
    while !stop.load(Ordering::SeqCst) {
        // Jam "HP" sama dengan yang dipakai PONG, seperti waktu tangkap sungguhan.
        let pts = start.elapsed().as_micros() as u64 + 1;
        for (data, keyframe) in encoder.encode(luma.load(Ordering::SeqCst)) {
            let header = VideoHeader {
                kind: VideoKind::Frame,
                keyframe,
                length: data.len() as u32,
                pts_us: pts,
            }
            .encode();
            if w.write_all(&header).is_err() || w.write_all(&data).is_err() {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

/// Jendela aplikasi milik proses tes ini (client lain yang sedang berjalan diabaikan).
fn own_window() -> Option<HWND> {
    let mut after = None;
    loop {
        // SAFETY: mencari di antara jendela tingkat atas.
        let hwnd = unsafe { FindWindowExW(None, after, w!("DeskpalClientWindow"), None) }.ok()?;
        let mut pid = 0;
        // SAFETY: hwnd hasil pencarian.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        if pid == std::process::id() {
            return Some(hwnd);
        }
        after = Some(hwnd);
    }
}

fn post(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) {
    // SAFETY: jendela milik proses ini.
    let _ = unsafe { PostMessageW(Some(hwnd), msg, WPARAM(wparam), LPARAM(lparam)) };
}

#[test]
#[ignore = "memunculkan jendela; jalankan dengan --ignored"]
fn e2e_window_session_pairs_decodes_forwards_input_and_probes() {
    let suffix: [u8; 8] = random_bytes().unwrap();
    let hex = to_hex(&suffix);
    let key = format!("Deskpal temporary {hex}");
    let dir = std::env::temp_dir().join(format!("deskpal-e2e-{hex}"));
    std::fs::create_dir_all(&dir).unwrap();

    let host = ClientCert::create_temporary("CN=Deskpal e2e host").unwrap();
    let host_fp = host.fingerprint().unwrap();
    let control = TcpListener::bind("127.0.0.1:0").unwrap();
    let video = TcpListener::bind("127.0.0.1:0").unwrap();
    let (control_port, video_port) = (
        control.local_addr().unwrap().port(),
        video.local_addr().unwrap().port(),
    );
    let luma = Arc::new(AtomicU8::new(BLACK_LUMA));
    let stop = Arc::new(AtomicBool::new(false));
    let (input_tx, input_rx) = channel();
    let host = Arc::new(host);
    let start = Instant::now();
    let control_thread = std::thread::spawn({
        let (host, luma) = (Arc::clone(&host), Arc::clone(&luma));
        move || {
            let (tcp, _) = control.accept().unwrap();
            let tls = server::accept(tcp, &host).unwrap();
            serve_control(tls, host_fp, &luma, &input_tx, start);
        }
    });
    let video_thread = std::thread::spawn({
        let (host, luma, stop) = (Arc::clone(&host), Arc::clone(&luma), Arc::clone(&stop));
        move || {
            let (tcp, _) = video.accept().unwrap();
            serve_video(server::accept(tcp, &host).unwrap(), &luma, &stop, start);
        }
    });
    // "Pengguna": klik tengah gambar lalu mengetik, setelah jendela tampil.
    let user = std::thread::spawn(|| {
        let deadline = Instant::now() + Duration::from_secs(10);
        let hwnd = loop {
            if let Some(h) = own_window() {
                break h;
            }
            assert!(Instant::now() < deadline, "jendela tidak muncul");
            std::thread::sleep(Duration::from_millis(50));
        };
        std::thread::sleep(Duration::from_secs(2));
        let mut rc = Default::default();
        // SAFETY: rc valid.
        unsafe { GetClientRect(hwnd, &mut rc) }.unwrap();
        let center = ((rc.bottom / 2) << 16 | (rc.right / 2)) as isize;
        post(hwnd, WM_LBUTTONDOWN, 1, center);
        post(hwnd, WM_LBUTTONUP, 0, center);
        post(hwnd, WM_CHAR, usize::from(b'h'), 0);
    });

    let csv = dir.join("latency.csv");
    let result = run(&AppOptions {
        host: "127.0.0.1".into(),
        data_dir: Some(dir.clone()),
        control_port: Some(control_port),
        video_port: Some(video_port),
        probe_count: 8,
        duration_secs: 30,
        stats_csv: Some(dir.join("stats.csv")),
        probe_csv: Some(csv.clone()),
        auto_confirm: true,
        identity_key: Some(key.clone()),
        ..Default::default()
    });
    stop.store(true, Ordering::SeqCst);
    user.join().unwrap();
    control_thread.join().unwrap();
    video_thread.join().unwrap();
    ClientCert::delete_persisted_key(&key).unwrap();
    result.unwrap();

    let report = std::fs::read_to_string(&csv).unwrap();
    println!("{report}");
    assert_eq!(report.lines().count(), 9);
    assert!(!report.contains("lost"), "setiap klik probe harus terlihat");
    let stats = std::fs::read_to_string(dir.join("stats.csv")).unwrap();
    println!("{stats}");
    assert!(stats.lines().count() >= 3);
    // Tidak ada antrean yang menumpuk: umur frame terakhir tetap kecil.
    let age: f64 = stats
        .lines()
        .last()
        .unwrap()
        .split(',')
        .nth(7)
        .unwrap()
        .parse()
        .unwrap();
    assert!(age.abs() < 100.0, "umur frame {age} ms");
    assert!(dir.join("trusted.dat").exists(), "pairing disimpan");

    let received: Vec<Message> = input_rx.try_iter().collect();
    let clicks: Vec<_> = received
        .iter()
        .filter_map(|m| match m {
            Message::Mouse(mouse) if mouse.button == 1 => Some(mouse),
            _ => None,
        })
        .collect();
    assert_eq!(clicks.len(), 2, "down + up: {received:?}");
    assert!(
        clicks[0].x.abs_diff(960) <= 2 && clicks[0].y.abs_diff(540) <= 2,
        "{clicks:?}"
    );
    assert!(
        received.contains(&Message::Text("h".into())),
        "{received:?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// HP tiruan untuk audio: menerima ATTACH lalu mengirim config dan paket hening tiap 20 ms.
fn serve_audio(mut s: TlsStream, sent: &AtomicU32) {
    let mut w = s.writer();
    let mut attach = [0u8; Attach::SIZE];
    s.read_exact(&mut attach).unwrap();
    assert_eq!(Attach::decode(&attach).unwrap().stream, Stream::Audio);
    let config = AudioConfig {
        opus_head: *b"OpusHead\x01\x02\x38\x01\x80\xbb\0\0\0\0\0",
    }
    .encode();
    let mut send = |kind, payload: &[u8]| {
        let header = AudioHeader {
            kind,
            length: payload.len() as u32,
            pts_us: 0,
        }
        .encode();
        w.write_all(&header).is_ok() && w.write_all(payload).is_ok()
    };
    if !send(AudioKind::Config, &config) {
        return;
    }
    while send(AudioKind::Opus, &[0xFC, 0xFF, 0xFE]) {
        sent.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn welcome(session_id: u32) -> Message {
    Message::Welcome(Welcome {
        session_id,
        width: 1920,
        height: 1080,
        dpi: 240,
        codec: link_proto::CODEC_H264,
        host_time_us: 1,
        fps: Some(60),
        capabilities: Some(capability::RESUME | capability::AUDIO),
    })
}

/// Menjawab ping sampai `cut` (putus paksa) atau GOODBYE/soket ditutup. `true` = GOODBYE.
fn pong_until(mut s: TlsStream, cut: Option<Duration>) -> bool {
    let mut w = s.writer();
    if let Some(after) = cut {
        let socket = s.writer();
        std::thread::spawn(move || {
            std::thread::sleep(after);
            socket.shutdown();
        });
    }
    while let Some(m) = read_message(&mut s) {
        match m {
            Message::Ping {
                seq,
                client_time_us,
            } => {
                let pong = Message::Pong {
                    seq,
                    client_time_us,
                    host_time_us: 1,
                };
                if w.write_all(&pong.encode().unwrap()).is_err() {
                    break;
                }
            }
            Message::Goodbye => return true,
            _ => {}
        }
    }
    false
}

#[test]
#[ignore = "memunculkan jendela dan memakai speaker; jalankan dengan --ignored"]
fn e2e_lost_connection_is_resumed_and_audio_plays() {
    let suffix: [u8; 8] = random_bytes().unwrap();
    let hex = to_hex(&suffix);
    let key = format!("Deskpal temporary {hex}");
    let dir = std::env::temp_dir().join(format!("deskpal-e2e-{hex}"));
    std::fs::create_dir_all(&dir).unwrap();

    let host = Arc::new(ClientCert::create_temporary("CN=Deskpal e2e host").unwrap());
    let host_fp = host.fingerprint().unwrap();
    let listen = || TcpListener::bind("127.0.0.1:0").unwrap();
    let (control, video, audio) = (listen(), listen(), listen());
    let port = |l: &TcpListener| l.local_addr().unwrap().port();
    let (control_port, video_port, audio_port) = (port(&control), port(&video), port(&audio));
    let audio_sent = Arc::new(AtomicU32::new(0));

    let control_thread = std::thread::spawn({
        let host = Arc::clone(&host);
        move || {
            // Sesi pertama: pairing, lalu koneksi diputus sesudah 3 detik.
            let (tcp, _) = control.accept().unwrap();
            let mut s = server::accept(tcp, &host).unwrap();
            let client_fp = sha256(&[s.peer_certificate()]).unwrap();
            let mut w = s.writer();
            let mut send = |m: Message| w.write_all(&m.encode().unwrap()).unwrap();
            let Some(Message::Hello(first)) = read_message(&mut s) else {
                panic!("HELLO diharapkan")
            };
            assert_ne!(
                first.flags & hello_flag::RESUME,
                0,
                "client mendukung resume"
            );
            assert_eq!(first.resume_session_id, 0);
            let nonce: [u8; 32] = random_bytes().unwrap();
            send(Message::PairingRequired {
                phone_name: "HP Tiruan".into(),
                commitment: pairing_commitment(&host_fp, &client_fp, &nonce).unwrap(),
            });
            read_message(&mut s).unwrap();
            send(Message::PairReveal(nonce));
            read_message(&mut s).unwrap();
            send(Message::PairResult(pair_result::TRUSTED));
            send(welcome(9));
            assert!(!pong_until(s, Some(Duration::from_secs(3))));

            // Sesi kedua: harus memulihkan sesi 9 tanpa pairing.
            let (tcp, _) = control.accept().unwrap();
            let mut s = server::accept(tcp, &host).unwrap();
            let Some(Message::Hello(second)) = read_message(&mut s) else {
                panic!("HELLO resume diharapkan")
            };
            assert_eq!(second.resume_session_id, 9);
            assert_eq!(second.flags & hello_flag::PAIR, 0);
            s.writer().write_all(&welcome(9).encode().unwrap()).unwrap();
            assert!(pong_until(s, None), "GOODBYE saat client ditutup");
        }
    });
    let data_thread =
        |listener: TcpListener, host: Arc<ClientCert>, sent: Arc<AtomicU32>, is_audio: bool| {
            std::thread::spawn(move || {
                let mut sockets = Vec::new();
                for _ in 0..2 {
                    let (tcp, _) = listener.accept().unwrap();
                    let tls = server::accept(tcp, &host).unwrap();
                    let sent = Arc::clone(&sent);
                    sockets.push(std::thread::spawn(move || {
                        if is_audio {
                            serve_audio(tls, &sent);
                        } else {
                            let luma = AtomicU8::new(BLACK_LUMA);
                            let stop = AtomicBool::new(false);
                            // Berakhir saat client menutup soket (tulis gagal).
                            serve_video(tls, &luma, &stop, Instant::now());
                        }
                    }));
                }
                for s in sockets {
                    s.join().unwrap();
                }
            })
        };
    let video_thread = data_thread(video, Arc::clone(&host), Arc::clone(&audio_sent), false);
    let audio_thread = data_thread(audio, Arc::clone(&host), Arc::clone(&audio_sent), true);

    let result = run(&AppOptions {
        host: "127.0.0.1".into(),
        data_dir: Some(dir.clone()),
        control_port: Some(control_port),
        video_port: Some(video_port),
        audio_port: Some(audio_port),
        audio: true,
        duration_secs: 6,
        auto_confirm: true,
        identity_key: Some(key.clone()),
        ..Default::default()
    });
    ClientCert::delete_persisted_key(&key).unwrap();
    result.unwrap();
    control_thread.join().unwrap();
    video_thread.join().unwrap();
    audio_thread.join().unwrap();
    let sent = audio_sent.load(Ordering::SeqCst);
    println!("paket audio terkirim: {sent}");
    assert!(sent > 100, "audio harus terus mengalir: {sent}");
    std::fs::remove_dir_all(&dir).unwrap();
}
