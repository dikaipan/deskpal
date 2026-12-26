//! R1: byte yang dihasilkan Rust harus sama persis dengan fixture dari client C++ (`cpp.txt`) dan
//! host Kotlin (`kotlin.txt`). Fixture dibuat ulang dengan `rust/fixtures/generate.ps1`.

use std::collections::BTreeMap;

use link_proto::{
    Attach, AudioConfig, AudioHeader, AudioKind, FileOffer, FileReply, Hello, Key, Message, Mouse,
    Stream, VideoHeader, VideoKind, Welcome, capability, error_code, hello_flag, pair_result,
};

const CPP: &str = include_str!("../../../fixtures/cpp.txt");
const KOTLIN_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/kotlin.txt");

fn parse(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let (k, v) = l.split_once(' ').expect("baris fixture: <label> <nilai>");
            (k.to_owned(), v.trim().to_owned())
        })
        .collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn range(start: u8) -> [u8; 32] {
    std::array::from_fn(|i| start.wrapping_add(i as u8))
}

/// Encode harus identik dengan fixture, dan decode fixture harus menghasilkan pesan yang sama.
fn check_frame(fx: &BTreeMap<String, String>, label: &str, msg: Message) {
    let want = fx
        .get(label)
        .unwrap_or_else(|| panic!("fixture '{label}' tidak ada"));
    assert_eq!(hex(&msg.encode().unwrap()), *want, "encode '{label}'");
    let bytes = unhex(want);
    let header: [u8; 8] = bytes[..8].try_into().unwrap();
    let h = link_proto::decode_frame_header(&header).unwrap();
    assert_eq!(h.length as usize, bytes.len() - 8, "panjang '{label}'");
    assert_eq!(
        Message::decode(h.msg_type, &bytes[8..]).unwrap(),
        msg,
        "decode '{label}'"
    );
}

fn check_raw(fx: &BTreeMap<String, String>, label: &str, bytes: &[u8]) {
    assert_eq!(hex(bytes), fx[label], "'{label}'");
}

#[test]
fn client_messages_match_cpp() {
    let fx = parse(CPP);
    check_frame(
        &fx,
        "hello-pair",
        Message::Hello(Hello {
            version: 1,
            client_name: "Laptop Han ✓".into(),
            launch: "com.android.chrome/.Main".into(),
            fps: 60,
            flags: hello_flag::PAIR | hello_flag::RESUME,
            resume_session_id: 0x0102_0304,
        }),
    );
    check_frame(
        &fx,
        "hello-resume",
        Message::Hello(Hello {
            version: 1,
            client_name: "x".into(),
            launch: String::new(),
            fps: 30,
            flags: hello_flag::RESUME,
            resume_session_id: 42,
        }),
    );
    check_frame(&fx, "pair-nonce", Message::PairNonce(range(0xA0)));
    check_frame(
        &fx,
        "pair-confirm-same",
        Message::PairConfirm { same: true },
    );
    check_frame(
        &fx,
        "pair-confirm-differ",
        Message::PairConfirm { same: false },
    );
    check_frame(
        &fx,
        "ping",
        Message::Ping {
            seq: 7,
            client_time_us: 0x1122_3344_5566_7788,
        },
    );
    check_frame(
        &fx,
        "probe-click",
        Message::ProbeClick {
            probe_id: 9,
            client_time_us: 123_456_789,
        },
    );
    check_frame(&fx, "request-keyframe", Message::RequestKeyframe);
    check_frame(
        &fx,
        "launch-app",
        Message::LaunchApp {
            component: "com.example/.A".into(),
            freeform: true,
        },
    );
    check_frame(
        &fx,
        "show-desktop-start",
        Message::ShowDesktop { open_start: true },
    );
    check_frame(&fx, "goodbye", Message::Goodbye);
    check_frame(
        &fx,
        "mouse-scroll",
        Message::Mouse(Mouse {
            action: 3,
            button: 0,
            buttons: 1,
            x: 1919,
            y: 1079,
            meta: 0x1000,
            scroll_h: -0.25,
            scroll_v: 1.5,
        }),
    );
    check_frame(
        &fx,
        "key-down",
        Message::Key(Key {
            action: 0,
            repeat: 2,
            keycode: 29,
            meta: 0x3000,
        }),
    );
    check_frame(&fx, "text", Message::Text("Halo, dunia ✓".into()));
    check_frame(&fx, "clipboard-enable", Message::ClipboardEnable(true));
    check_frame(
        &fx,
        "clipboard-text",
        Message::ClipboardText("salin ✓".into()),
    );
}

#[test]
fn data_streams_match_cpp() {
    let fx = parse(CPP);
    for (label, stream) in [
        ("attach-video", Stream::Video),
        ("attach-file", Stream::File),
        ("attach-audio", Stream::Audio),
    ] {
        let a = Attach {
            session_id: 0xA1B2_C3D4,
            stream,
        };
        check_raw(&fx, label, &a.encode());
        assert_eq!(
            Attach::decode(&unhex(&fx[label]).try_into().unwrap()).unwrap(),
            a
        );
    }
    let offer = FileOffer {
        name: "laporan ñ.pdf".into(),
        size: 1_234_567_890,
    };
    check_raw(&fx, "file-offer", &offer.encode().unwrap());
    assert_eq!(FileOffer::decode(&unhex(&fx["file-offer"])).unwrap(), offer);
    check_raw(
        &fx,
        "file-chunk-header",
        &link_proto::FILE_CHUNK.to_le_bytes(),
    );
    check_raw(&fx, "file-end", &0u32.to_le_bytes());
}

/// Sisi HP. Berkas `kotlin.txt` dibuat lewat Gradle; bila belum ada, tes ini GAGAL dengan pesan
/// jelas agar R1 tidak dianggap selesai tanpa bukti Kotlin.
#[test]
fn host_messages_match_kotlin() {
    let text = std::fs::read_to_string(KOTLIN_PATH).unwrap_or_else(|_| {
        panic!(
            "{KOTLIN_PATH} belum ada: jalankan rust\\fixtures\\generate.ps1 \
             (butuh Android SDK Build-Tools 35 dengan lisensi disetujui)"
        )
    });
    let fx = parse(&text);
    check_frame(
        &fx,
        "welcome",
        Message::Welcome(Welcome {
            session_id: 0x0A0B_0C0D,
            width: 1920,
            height: 1080,
            dpi: 160,
            codec: link_proto::CODEC_H264,
            host_time_us: 0x0102_0304_0506_0708,
            fps: Some(60),
            capabilities: Some(capability::CLIPBOARD | capability::FILE_DROP | capability::RESUME),
        }),
    );
    check_frame(
        &fx,
        "error-session",
        Message::Error {
            code: error_code::SESSION,
            message: "gagal membuat sesi ✓".into(),
        },
    );
    let pairing = Message::decode(
        link_proto::msg_type::PAIRING_REQUIRED,
        &unhex(&fx["pairing-required"])[8..],
    )
    .unwrap();
    let Message::PairingRequired { commitment, .. } = pairing else {
        panic!("bukan PAIRING_REQUIRED")
    };
    check_frame(
        &fx,
        "pairing-required",
        Message::PairingRequired {
            phone_name: "iQOO I2401".into(),
            commitment,
        },
    );
    // Komitmen Kotlin = komitmen C++ (dihitung dari input tetap yang sama).
    assert_eq!(hex(&commitment), parse(CPP)["pair-commitment"]);
    check_frame(&fx, "pair-reveal", Message::PairReveal(range(0x40)));
    check_frame(
        &fx,
        "pair-result-trusted",
        Message::PairResult(pair_result::TRUSTED),
    );
    check_frame(
        &fx,
        "pair-result-once",
        Message::PairResult(pair_result::ONCE),
    );
    check_frame(
        &fx,
        "pong",
        Message::Pong {
            seq: 7,
            client_time_us: 0x1122_3344_5566_7788,
            host_time_us: 99,
        },
    );
    check_frame(
        &fx,
        "probe-ack",
        Message::ProbeAck {
            probe_id: 9,
            host_time_us: 123_456_789,
        },
    );
    check_frame(
        &fx,
        "stats",
        Message::Stats {
            frames_encoded: 60,
            bytes_sent: 1_000_000,
            frames_dropped: 2,
        },
    );
    check_frame(
        &fx,
        "clipboard-state",
        Message::ClipboardState {
            active: false,
            message: "HP terkunci".into(),
        },
    );
    check_frame(
        &fx,
        "clipboard-text-host",
        Message::ClipboardText("salin ✓".into()),
    );
    let config = VideoHeader {
        kind: VideoKind::Config,
        keyframe: false,
        length: 25,
        pts_us: 0,
    };
    check_raw(&fx, "video-config", &config.encode());
    let key = VideoHeader {
        kind: VideoKind::Frame,
        keyframe: true,
        length: 70_000,
        pts_us: 0x01_0203_0405,
    };
    check_raw(&fx, "video-keyframe", &key.encode());
    assert_eq!(
        VideoHeader::decode(&unhex(&fx["video-keyframe"]).try_into().unwrap()).unwrap(),
        key
    );
    let audio = AudioHeader {
        kind: AudioKind::Opus,
        length: 300,
        pts_us: 0x0A_0B0C,
    };
    check_raw(&fx, "audio-header", &audio.encode());
    let head = *b"OpusHead\x01\x02\x38\x01\x80\xbb\0\0\0\0\0";
    check_raw(
        &fx,
        "audio-config",
        &AudioConfig { opus_head: head }.encode(),
    );
    let reply = FileReply {
        success: true,
        message: "Tersimpan di Download".into(),
    };
    check_raw(&fx, "file-reply-ok", &reply.encode().unwrap());
}

#[test]
fn pairing_codes_agree_between_cpp_and_kotlin() {
    let Ok(kotlin) = std::fs::read_to_string(KOTLIN_PATH) else {
        panic!("{KOTLIN_PATH} belum ada (lihat host_messages_match_kotlin)");
    };
    let (cpp, kotlin) = (parse(CPP), parse(&kotlin));
    for label in ["pair-code", "pair-code-2"] {
        assert_eq!(cpp[label], kotlin[label], "{label}");
    }
}
