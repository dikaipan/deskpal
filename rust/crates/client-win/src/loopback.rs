//! Tes loopback: host tiruan (TLS 1.3 Schannel, sertifikat sementara) lawan client sungguhan.
//! Tidak menyentuh identitas atau daftar HP tepercaya milik pengguna.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread::JoinHandle;
use std::time::Duration;

use link_proto::{
    Attach, FrameHeader, Message, Stream, VideoHeader, VideoKind, Welcome, capability,
    decode_frame_header, error_code, pair_result,
};
use link_security::{TrustStore, TrustedPhone, pairing_commitment, random_bytes, sha256, to_hex};

use crate::cert::ClientCert;
use crate::error::Error;
use crate::link::{ConnectOptions, PinPolicy};
use crate::security::TrustSecurity;
use crate::session::{Summary, record};
use crate::tls::{TlsStream, server};

fn read_message(s: &mut TlsStream) -> Option<Message> {
    let mut header = [0u8; FrameHeader::SIZE];
    s.read_exact(&mut header).ok()?;
    let FrameHeader { msg_type, length } = decode_frame_header(&header).ok()?;
    let mut payload = vec![0u8; length as usize];
    s.read_exact(&mut payload).ok()?;
    Message::decode(msg_type, &payload).ok()
}

fn write_message(w: &mut impl Write, m: &Message) {
    w.write_all(&m.encode().unwrap()).unwrap();
}

struct FakeHost {
    control_port: u16,
    video_port: u16,
    threads: Vec<JoinHandle<()>>,
}

impl FakeHost {
    /// `pairing` = host meminta pairing (menjawab HELLO dengan PAIRING_REQUIRED).
    fn start(host_cert: ClientCert, client_fp: [u8; 32], pairing: bool) -> Self {
        let control = TcpListener::bind("127.0.0.1:0").unwrap();
        let video = TcpListener::bind("127.0.0.1:0").unwrap();
        let (control_port, video_port) = (
            control.local_addr().unwrap().port(),
            video.local_addr().unwrap().port(),
        );
        let host_cert = std::sync::Arc::new(host_cert);
        let host_fp = host_cert.fingerprint().unwrap();
        let cert_for_video = std::sync::Arc::clone(&host_cert);
        let control_thread = std::thread::spawn(move || {
            let (tcp, _) = control.accept().unwrap();
            let mut s = server::accept(tcp, &host_cert).unwrap();
            let mut w = s.writer();
            let Some(Message::Hello(hello)) = read_message(&mut s) else {
                panic!("HELLO diharapkan")
            };
            assert_eq!(hello.version, link_proto::VERSION);
            let wants_pair = hello.flags & link_proto::hello_flag::PAIR != 0;
            assert_eq!(wants_pair, pairing, "flag pairing di HELLO");
            if pairing {
                let host_nonce: [u8; 32] = random_bytes().unwrap();
                write_message(
                    &mut w,
                    &Message::PairingRequired {
                        phone_name: "HP Tiruan".into(),
                        commitment: pairing_commitment(&host_fp, &client_fp, &host_nonce).unwrap(),
                    },
                );
                let Some(Message::PairNonce(_)) = read_message(&mut s) else {
                    panic!("PAIR_NONCE diharapkan")
                };
                write_message(&mut w, &Message::PairReveal(host_nonce));
                let Some(Message::PairConfirm { same: true }) = read_message(&mut s) else {
                    panic!("PAIR_CONFIRM(sama) diharapkan")
                };
                write_message(&mut w, &Message::PairResult(pair_result::TRUSTED));
            }
            write_message(
                &mut w,
                &Message::Welcome(Welcome {
                    session_id: 7,
                    width: 1080,
                    height: 2400,
                    dpi: 420,
                    codec: link_proto::CODEC_H264,
                    host_time_us: 1_000_000,
                    fps: Some(60),
                    capabilities: Some(capability::RESUME),
                }),
            );
            while let Some(m) = read_message(&mut s) {
                match m {
                    Message::Ping {
                        seq,
                        client_time_us,
                    } => write_message(
                        &mut w,
                        &Message::Pong {
                            seq,
                            client_time_us,
                            host_time_us: 5_000_000,
                        },
                    ),
                    Message::Goodbye => break,
                    _ => {}
                }
            }
        });
        let video_thread = std::thread::spawn(move || {
            let (tcp, _) = video.accept().unwrap();
            let mut s = server::accept(tcp, &cert_for_video).unwrap();
            let mut w = s.writer();
            let mut attach = [0u8; Attach::SIZE];
            s.read_exact(&mut attach).unwrap();
            let attach = Attach::decode(&attach).unwrap();
            assert_eq!((attach.session_id, attach.stream), (7, Stream::Video));
            let send = |w: &mut crate::tls::TlsWriter, kind, keyframe, body: &[u8]| {
                let header = VideoHeader {
                    kind,
                    keyframe,
                    length: body.len() as u32,
                    pts_us: 0,
                }
                .encode();
                w.write_all(&header).unwrap();
                w.write_all(body).unwrap();
            };
            send(&mut w, VideoKind::Config, false, &[0, 0, 0, 1, 0x67, 1]);
            // Frame non-keyframe sebelum keyframe harus dibuang oleh perekam.
            send(&mut w, VideoKind::Frame, false, &[0, 0, 0, 1, 0x41, 9]);
            send(&mut w, VideoKind::Frame, true, &[0, 0, 0, 1, 0x65, 2]);
            // Frame besar: melintasi beberapa rekaman TLS.
            let big = vec![0xABu8; 300_000];
            send(&mut w, VideoKind::Frame, false, &big);
            let mut sink = [0u8; 1];
            let _ = s.read(&mut sink); // tahan sampai client menutup
        });
        Self {
            control_port,
            video_port,
            threads: vec![control_thread, video_thread],
        }
    }

    fn finish(self) {
        for t in self.threads {
            t.join().unwrap();
        }
    }
}

fn run(trusted: bool, pairing: bool) -> (Summary, Vec<u8>, TrustSecurity, String) {
    let client = ClientCert::create_temporary("CN=Deskpal loopback client").unwrap();
    let host = ClientCert::create_temporary("CN=Deskpal loopback host").unwrap();
    let client_fp = client.fingerprint().unwrap();
    let host_fp_hex = to_hex(&host.fingerprint().unwrap());
    let mut trust = TrustStore::default();
    if trusted {
        trust.put(TrustedPhone {
            fingerprint_hex: host_fp_hex.clone(),
            name: "HP Tiruan".into(),
            last_host: "127.0.0.1".into(),
        });
    }
    let fake = FakeHost::start(host, client_fp, pairing);
    let mut options = ConnectOptions::new("127.0.0.1", "tes");
    options.control_port = fake.control_port;
    options.video_port = fake.video_port;
    let mut security = TrustSecurity {
        trust,
        trust_path: None,
        policy: PinPolicy::default(),
        host: "127.0.0.1".into(),
        confirm: Box::new(|_, code| {
            assert_eq!(code.len(), 7, "kode ditampilkan 'abc def'");
            true
        }),
        phone_name: String::new(),
    };
    let mut out = Vec::new();
    let summary = record(
        &options,
        &client,
        &mut security,
        &mut out,
        Duration::from_millis(1500),
        |_| {},
    )
    .unwrap();
    fake.finish();
    (summary, out, security, host_fp_hex)
}

fn expected_stream() -> Vec<u8> {
    let mut v = vec![0, 0, 0, 1, 0x67, 1, 0, 0, 0, 1, 0x65, 2];
    v.extend(std::iter::repeat_n(0xAB, 300_000));
    v
}

#[test]
fn trusted_phone_streams_video_without_pairing() {
    let (summary, out, _, _) = run(true, false);
    assert_eq!(summary.session_id, 7);
    assert_eq!(
        (summary.width, summary.height, summary.fps),
        (1080, 2400, Some(60))
    );
    assert_eq!(
        (summary.config_packets, summary.frames, summary.keyframes),
        (1, 2, 1)
    );
    assert_eq!(out, expected_stream());
    assert!(summary.rtt_us > 0, "ada pong → RTT terukur");
}

#[test]
fn unknown_phone_pairs_then_streams_and_is_remembered() {
    let (summary, out, security, host_fp_hex) = run(false, true);
    assert_eq!(out, expected_stream());
    assert_eq!(summary.frames, 2);
    assert_eq!(security.trust.find(&host_fp_hex).unwrap().name, "HP Tiruan");
}

#[test]
fn pinned_phone_replaced_by_stranger_is_refused() {
    let client = ClientCert::create_temporary("CN=Deskpal loopback client").unwrap();
    let host = ClientCert::create_temporary("CN=Deskpal loopback host").unwrap();
    let client_fp = client.fingerprint().unwrap();
    let control = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = control.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let (tcp, _) = control.accept().unwrap();
        let _ = server::accept(tcp, &host); // client memutus setelah handshake
    });
    let mut options = ConnectOptions::new("127.0.0.1", "tes");
    options.control_port = port;
    let mut security = TrustSecurity {
        trust: TrustStore::default(),
        trust_path: None,
        policy: PinPolicy {
            expected_fp: Some(to_hex(&sha256(&[b"HP yang diharapkan"]).unwrap())),
            ..Default::default()
        },
        host: "127.0.0.1".into(),
        confirm: Box::new(|_, _| panic!("tidak boleh pairing")),
        phone_name: String::new(),
    };
    let err = record(
        &options,
        &client,
        &mut security,
        &mut Vec::new(),
        Duration::from_secs(1),
        |_| {},
    )
    .unwrap_err();
    assert!(err.to_string().contains("berbeda"), "{err}");
    let _ = client_fp;
    handle.join().unwrap();
}

/// HP menolak resume: hanya kode 7 yang menghentikan percobaan ulang.
#[test]
fn refused_resume_tells_gone_session_from_busy_one() {
    for (code, gone) in [
        (error_code::SESSION_GONE, true),
        (error_code::SESSION, false),
    ] {
        let client = ClientCert::create_temporary("CN=Deskpal loopback client").unwrap();
        let host = ClientCert::create_temporary("CN=Deskpal loopback host").unwrap();
        let host_fp_hex = to_hex(&host.fingerprint().unwrap());
        let control = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = control.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (tcp, _) = control.accept().unwrap();
            let mut s = server::accept(tcp, &host).unwrap();
            let mut w = s.writer();
            let Some(Message::Hello(hello)) = read_message(&mut s) else {
                panic!("HELLO diharapkan")
            };
            assert_eq!(hello.resume_session_id, 7);
            write_message(
                &mut w,
                &Message::Error {
                    code,
                    message: "ditolak".into(),
                },
            );
            let _ = read_message(&mut s); // tahan sampai client menutup
        });
        let mut trust = TrustStore::default();
        trust.put(TrustedPhone {
            fingerprint_hex: host_fp_hex,
            name: "HP Tiruan".into(),
            last_host: "127.0.0.1".into(),
        });
        let mut options = ConnectOptions::new("127.0.0.1", "tes");
        options.control_port = port;
        options.resume_session_id = 7;
        let mut security = TrustSecurity {
            trust,
            trust_path: None,
            policy: PinPolicy::default(),
            host: "127.0.0.1".into(),
            confirm: Box::new(|_, _| panic!("tidak boleh pairing")),
            phone_name: String::new(),
        };
        let err = record(
            &options,
            &client,
            &mut security,
            &mut Vec::new(),
            Duration::from_secs(1),
            |_| {},
        )
        .unwrap_err();
        assert_eq!(matches!(err, Error::SessionGone), gone, "{code}: {err}");
        handle.join().unwrap();
    }
}
