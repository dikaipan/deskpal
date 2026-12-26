//! Sesi Deskpal Link v1 sisi client: control + video, pairing, PING untuk RTT/offset jam.
//! Setara `LinkClient.cpp`; keputusan keamanan lewat trait [`Security`].

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use link_proto::{
    Attach, FrameHeader, Message, Stream, VideoHeader, VideoKind, Welcome, capability,
    decode_frame_header, error_code, hello_flag, pair_result, port,
};
use link_security::{pairing_code, pairing_commitment, random_bytes, sha256, to_hex};

use crate::cert::ClientCert;
use crate::error::{Error, Result};
use crate::tls::{TlsStream, TlsWriter};

/// Jam monotonik client dalam mikrodetik (basis semua `client_time_us`).
pub fn now_us() -> i64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_micros() as i64
}

/// Keputusan yang bergantung pada pengguna dan penyimpanan kepercayaan.
pub trait Security {
    /// Setelah handshake TLS control: `Ok(true)` = HP sudah dipercaya, `Ok(false)` = perlu
    /// pairing, `Err` = tolak koneksi.
    fn check_host(&mut self, host_fp_hex: &str) -> Result<bool>;
    /// Pairing: tampilkan `code`; `true` bila orang di laptop melihat kode yang sama di HP.
    fn confirm_code(&mut self, phone_name: &str, code: &str) -> bool;
    /// Pairing diterima di HP. `trusted` = "Percayai" (simpan), `false` = "Izinkan sekali".
    fn on_paired(&mut self, host_fp_hex: &str, phone_name: &str, trusted: bool);
}

#[derive(Debug, Clone)]
pub struct ConnectOptions {
    pub host: String,
    pub control_port: u16,
    pub video_port: u16,
    pub client_name: String,
    /// Komponen Android untuk dibuka sebagai jendela; kosong = desktop saja.
    pub launch: String,
    /// FPS yang diminta (0 = 60); HP boleh memilih lebih rendah.
    pub fps: u16,
    /// Meminta HP menahan sesi bila koneksi putus. Biarkan `false` selama pemanggil tidak
    /// menyambung ulang (R4): sesi yang ditahan membuat HP menolak sambungan baru 5 menit.
    pub resumable: bool,
    /// Sesi yang dipulihkan; 0 = sesi baru.
    pub resume_session_id: u32,
    /// `hello_flag::DESKTOP` / `MIRROR`; 0 = pilihan di HP.
    pub mode_flags: u8,
    pub connect_timeout: Duration,
}

impl ConnectOptions {
    pub fn new(host: impl Into<String>, client_name: impl Into<String>) -> Self {
        Self {
            host: host.into(),
            control_port: port::CONTROL,
            video_port: port::VIDEO,
            client_name: client_name.into(),
            launch: String::new(),
            fps: 0,
            resumable: false,
            resume_session_id: 0,
            mode_flags: 0,
            connect_timeout: Duration::from_secs(5),
        }
    }
}

/// Satu paket video H.264 Annex-B (kind config atau frame).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPacket {
    pub kind: VideoKind,
    pub keyframe: bool,
    /// Jam HP.
    pub pts_us: u64,
    /// Jam client saat byte terakhir tiba.
    pub received_us: i64,
    pub data: Vec<u8>,
}

/// Peristiwa dari thread penerima.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Video(VideoPacket),
    Stats {
        frames_encoded: u32,
        bytes_sent: u32,
        frames_dropped: u32,
    },
    ProbeAck {
        probe_id: u32,
        host_time_us: u64,
    },
    ClipboardText(String),
    ClipboardState {
        active: bool,
        message: String,
    },
    /// `ERROR` dari HP sesudah sesi berjalan (sesi tidak otomatis berakhir).
    HostError {
        code: u32,
        message: String,
    },
    /// Jawaban HP atas `RELAY_OFFER`.
    RelayResult(u8),
    /// Koneksi berakhir; dikirim paling banyak sekali.
    Disconnected(String),
}

/// Teks ERROR dari HP yang layak ditampilkan (sama dengan `HostErrorText` C++).
pub fn host_error_text(code: u32, message: &str) -> String {
    match code {
        error_code::PAIRING_REJECTED => crate::lang::tr(
            "Pairing ditolak di HP.",
            "Pairing was rejected on the phone.",
        )
        .into(),
        error_code::PAIRING_TIMEOUT => crate::lang::tr(
            "Pairing dibatalkan: tidak ada jawaban di HP dalam 60 detik.",
            "Pairing cancelled: no answer on the phone within 60 seconds.",
        )
        .into(),
        error_code::PAIRING_BUSY => crate::lang::tr(
            "HP sedang melayani pairing laptop lain. Coba lagi sebentar.",
            "The phone is pairing another laptop. Try again shortly.",
        )
        .into(),
        error_code::BUSY => crate::lang::tr(
            "HP sedang dipakai laptop lain.",
            "The phone is in use by another laptop.",
        )
        .into(),
        _ => format!("host refused (code {code}): {message}"),
    }
}

pub(crate) fn tcp_connect(host: &str, port: u16, timeout: Duration) -> Result<TcpStream> {
    let addrs = (host, port).to_socket_addrs().map_err(|e| {
        Error::Refused(crate::trf!(
            "tidak bisa menemukan {host}: {e}",
            "cannot find {host}: {e}"
        ))
    })?;
    let mut last = None;
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, timeout) {
            Ok(s) => {
                s.set_nodelay(true)?;
                s.set_read_timeout(Some(timeout))?;
                s.set_write_timeout(Some(timeout))?;
                return Ok(s);
            }
            Err(e) => last = Some(e),
        }
    }
    let why = last.map_or_else(
        || crate::lang::tr("tidak ada alamat", "no address").to_owned(),
        |e| e.to_string(),
    );
    Err(Error::Refused(crate::trf!(
        "tidak bisa tersambung ke {host}:{port} ({why})",
        "cannot connect to {host}:{port} ({why})"
    )))
}

fn read_frame(stream: &mut TlsStream) -> Result<Message> {
    let mut header = [0u8; FrameHeader::SIZE];
    stream.read_exact(&mut header)?;
    let FrameHeader { msg_type, length } = decode_frame_header(&header)?;
    let mut payload = vec![0u8; length as usize];
    stream.read_exact(&mut payload)?;
    Ok(Message::decode(msg_type, &payload)?)
}

fn send(writer: &mut TlsWriter, message: &Message) -> Result<()> {
    writer.write_all(&message.encode()?)?;
    Ok(())
}

/// Sesi yang sedang berjalan. Berhenti (dan menunggu semua thread) saat `stop()` atau di-drop.
pub struct LinkClient {
    welcome: Welcome,
    host_fp_hex: String,
    control: TlsWriter,
    video: TlsWriter,
    running: Arc<AtomicBool>,
    rtt_us: Arc<AtomicI64>,
    offset_us: Arc<AtomicI64>,
    threads: Vec<JoinHandle<()>>,
}

impl LinkClient {
    /// Menyambung control, HELLO/WELCOME (dan pairing bila perlu), attach video, lalu
    /// menjalankan thread penerima. Peristiwa datang lewat `Receiver`.
    pub fn connect(
        options: &ConnectOptions,
        cert: &ClientCert,
        security: &mut dyn Security,
    ) -> Result<(Self, Receiver<Event>)> {
        let client_fp = cert.fingerprint()?;
        let timeout = options.connect_timeout;

        let tcp = tcp_connect(&options.host, options.control_port, timeout)?;
        let mut control = TlsStream::connect(tcp, &options.host, cert)?;
        let host_fp = sha256(&[control.peer_certificate()])?;
        let host_fp_hex = to_hex(&host_fp);
        let mut writer = control.writer();
        let trusted = security.check_host(&host_fp_hex)?;

        send(
            &mut writer,
            &Message::Hello(link_proto::Hello {
                version: link_proto::VERSION,
                client_name: options.client_name.clone(),
                launch: options.launch.clone(),
                fps: options.fps,
                flags: (if trusted { 0 } else { hello_flag::PAIR })
                    | (if options.resumable || options.resume_session_id != 0 {
                        hello_flag::RESUME
                    } else {
                        0
                    })
                    | (options.mode_flags & (hello_flag::DESKTOP | hello_flag::MIRROR)),
                resume_session_id: options.resume_session_id,
            }),
        )?;

        let mut reply = read_frame(&mut control).map_err(closed_during("handshake"))?;
        let mut trusted = trusted;
        if let Message::PairingRequired {
            phone_name,
            commitment,
        } = reply
        {
            if options.resume_session_id != 0 {
                return Err(Error::Refused(
                    "Resume ditolak: laptop perlu pairing ulang".into(),
                ));
            }
            // Pairing menunggu manusia; koneksi normal dibatasi 5 detik.
            control.set_read_timeout(Some(Duration::from_secs(65)))?;
            pair(
                &mut control,
                &mut writer,
                &host_fp,
                &client_fp,
                &phone_name,
                &commitment,
                security,
            )?;
            trusted = true;
            reply = read_frame(&mut control).map_err(closed_during("handshake"))?;
        }
        let welcome = match reply {
            Message::Error { code, .. }
                if code == error_code::SESSION_GONE && options.resume_session_id != 0 =>
            {
                return Err(Error::SessionGone);
            }
            Message::Error { code, message } => {
                return Err(Error::Refused(host_error_text(code, &message)));
            }
            // Laptop meminta pairing karena belum mengenal HP; HP tidak boleh melewatinya.
            Message::Welcome(_) if !trusted => {
                return Err(Error::Refused("the phone skipped pairing".into()));
            }
            Message::Welcome(w) => w,
            other => {
                return Err(Error::Protocol(format!(
                    "balasan tak terduga (tipe {})",
                    other.msg_type()
                )));
            }
        };
        if welcome.codec != link_proto::CODEC_H264 {
            return Err(Error::Protocol("bad WELCOME: codec bukan H.264".into()));
        }
        if options.resume_session_id != 0 && welcome.session_id != options.resume_session_id {
            return Err(Error::Refused(
                "HP tidak memulihkan sesi yang diminta".into(),
            ));
        }
        control.set_read_timeout(Some(timeout))?;

        // Video: soket kedua ke HP yang sama.
        let video_tcp = tcp_connect(&options.host, options.video_port, timeout)?;
        let video = TlsStream::connect(video_tcp, &options.host, cert)?;
        if sha256(&[video.peer_certificate()])? != host_fp {
            return Err(Error::Refused(
                "the phone's certificate changed between connections".into(),
            ));
        }
        let mut video_writer = video.writer();
        video_writer.write_all(
            &Attach {
                session_id: welcome.session_id,
                stream: Stream::Video,
            }
            .encode(),
        )?;
        // Desktop statis bisa tidak menghasilkan frame; detak jantung ada di control.
        video.set_read_timeout(None)?;

        let running = Arc::new(AtomicBool::new(true));
        let reported = Arc::new(AtomicBool::new(false));
        // Antrean dibatasi: bila dekoder tertinggal, pembacaan video menunggu (tekanan balik TCP).
        let (tx, rx) = sync_channel(8);
        let rtt_us = Arc::new(AtomicI64::new(0));
        let offset_us = Arc::new(AtomicI64::new(0));
        let last_pong_us = Arc::new(AtomicI64::new(now_us()));
        let disconnect = Disconnect {
            running: Arc::clone(&running),
            reported,
            tx: tx.clone(),
        };
        let samples = Arc::new(Mutex::new(Vec::<(i64, i64)>::new()));

        let threads = vec![
            std::thread::Builder::new()
                .name("deskpal-control".into())
                .spawn({
                    let d = disconnect.clone();
                    let (rtt, off, pong, samples) = (
                        Arc::clone(&rtt_us),
                        Arc::clone(&offset_us),
                        Arc::clone(&last_pong_us),
                        Arc::clone(&samples),
                    );
                    move || control_loop(control, &d, &rtt, &off, &pong, &samples)
                })?,
            std::thread::Builder::new()
                .name("deskpal-video".into())
                .spawn({
                    let d = disconnect.clone();
                    move || video_loop(video, &d)
                })?,
            std::thread::Builder::new()
                .name("deskpal-ping".into())
                .spawn({
                    let (w, d, pong) = (writer.clone(), disconnect, last_pong_us);
                    move || ping_loop(w, &d, &pong)
                })?,
        ];

        Ok((
            Self {
                welcome,
                host_fp_hex,
                control: writer,
                video: video_writer,
                running,
                rtt_us,
                offset_us,
                threads,
            },
            rx,
        ))
    }

    pub fn welcome(&self) -> &Welcome {
        &self.welcome
    }

    /// Sidik jari HP (hex) yang dilihat di TLS.
    pub fn host_fingerprint(&self) -> &str {
        &self.host_fp_hex
    }

    /// Apakah HP mengiklankan kemampuan ini (`WELCOME.capabilities`).
    pub fn has_capability(&self, bit: u32) -> bool {
        self.welcome.capabilities.is_some_and(|c| c & bit != 0)
    }

    pub fn send(&self, message: &Message) -> Result<()> {
        send(&mut self.control.clone(), message)
    }

    /// Pengirim control yang bisa dipindah ke thread lain.
    pub fn sender(&self) -> LinkSender {
        LinkSender {
            control: self.control.clone(),
            rtt_us: Arc::clone(&self.rtt_us),
            offset_us: Arc::clone(&self.offset_us),
        }
    }

    /// Mengakhiri sesi segera tanpa grace (hanya bila HP mendukung resume, seperti C++).
    pub fn goodbye(&self) {
        if self.has_capability(capability::RESUME) {
            let _ = self.send(&Message::Goodbye);
        }
    }

    /// RTT terkecil dari ping terbaru (µs); 0 = belum ada.
    pub fn rtt_us(&self) -> i64 {
        self.rtt_us.load(Ordering::Relaxed)
    }

    /// `host_time_us - client_time_us` dari ping dengan RTT terkecil; valid setelah `rtt_us() > 0`.
    pub fn clock_offset_us(&self) -> i64 {
        self.offset_us.load(Ordering::Relaxed)
    }

    /// Berhenti dan menunggu semua thread. Aman dipanggil berulang.
    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        self.control.shutdown();
        self.video.shutdown();
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

impl Drop for LinkClient {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Sisi kirim sesi beserta statistik jam; boleh di-clone ke thread lain.
#[derive(Clone)]
pub struct LinkSender {
    control: TlsWriter,
    rtt_us: Arc<AtomicI64>,
    offset_us: Arc<AtomicI64>,
}

impl LinkSender {
    /// Gagal kirim diabaikan: putusnya koneksi dilaporkan lewat `Event::Disconnected`.
    pub fn send(&self, message: &Message) {
        let _ = send(&mut self.control.clone(), message);
    }

    pub fn rtt_us(&self) -> i64 {
        self.rtt_us.load(Ordering::Relaxed)
    }

    pub fn clock_offset_us(&self) -> i64 {
        self.offset_us.load(Ordering::Relaxed)
    }
}

fn closed_during(phase: &'static str) -> impl FnOnce(Error) -> Error {
    move |e| match e {
        Error::Io(_) => Error::Protocol(format!("connection closed during {phase}")),
        other => other,
    }
}

/// Pairing dengan perbandingan angka + komitmen nonce (PROTOCOL.md "Pairing", ADR-009).
fn pair(
    control: &mut TlsStream,
    writer: &mut TlsWriter,
    host_fp: &[u8; 32],
    client_fp: &[u8; 32],
    phone_name: &str,
    commitment: &[u8; 32],
    security: &mut dyn Security,
) -> Result<()> {
    let client_nonce: [u8; 32] = random_bytes()?;
    send(writer, &Message::PairNonce(client_nonce))
        .map_err(|_| Error::Protocol("connection lost during pairing".into()))?;
    let Message::PairReveal(host_nonce) = read_frame(control)
        .map_err(|_| Error::Protocol("pairing failed (no PAIR_REVEAL)".into()))?
    else {
        return Err(Error::Protocol("pairing failed (no PAIR_REVEAL)".into()));
    };
    if &pairing_commitment(host_fp, client_fp, &host_nonce)? != commitment {
        // Nonce HP tidak sesuai komitmennya: mungkin ada pihak di tengah.
        return Err(Error::Refused(
            "Pairing dibatalkan: pemeriksaan keamanan gagal (kemungkinan ada perangkat lain di \
             tengah jaringan)."
                .into(),
        ));
    }
    let code = pairing_code(host_fp, client_fp, &host_nonce, &client_nonce)?;
    let same = security.confirm_code(phone_name, &code);
    // HP mungkin sudah menolak dan menutup koneksi.
    if send(writer, &Message::PairConfirm { same }).is_err() {
        return Err(Error::Refused(
            if same {
                crate::lang::tr(
                    "Pairing ditolak di HP atau waktunya habis.",
                    "Pairing was rejected on the phone or timed out.",
                )
            } else {
                crate::lang::tr("Pairing dibatalkan.", "Pairing cancelled.")
            }
            .into(),
        ));
    }
    if !same {
        return Err(Error::Refused(
            crate::lang::tr(
                "Pairing dibatalkan: kode tidak sama.",
                "Pairing cancelled: the codes differ.",
            )
            .into(),
        ));
    }
    let outcome = match read_frame(control) {
        Ok(Message::PairResult(r)) => r,
        Ok(Message::Error { code, message }) => {
            return Err(Error::Refused(host_error_text(code, &message)));
        }
        Ok(_) => return Err(Error::Protocol("pairing failed (bad PAIR_RESULT)".into())),
        Err(_) => {
            return Err(Error::Refused(
                crate::lang::tr(
                    "Pairing ditolak di HP atau koneksi putus.",
                    "Pairing was rejected on the phone or the connection dropped.",
                )
                .into(),
            ));
        }
    };
    if outcome != pair_result::TRUSTED && outcome != pair_result::ONCE {
        return Err(Error::Protocol("pairing failed (bad PAIR_RESULT)".into()));
    }
    security.on_paired(
        &to_hex(host_fp),
        phone_name,
        outcome == pair_result::TRUSTED,
    );
    Ok(())
}

#[derive(Clone)]
struct Disconnect {
    running: Arc<AtomicBool>,
    reported: Arc<AtomicBool>,
    tx: SyncSender<Event>,
}

impl Disconnect {
    /// Melaporkan putus sekali, hanya bila bukan karena `stop()`.
    fn report(&self, reason: &str) {
        if !self.running.load(Ordering::SeqCst) || self.reported.swap(true, Ordering::SeqCst) {
            return;
        }
        self.deliver(Event::Disconnected(reason.to_owned()));
    }

    /// Mengirim peristiwa; menunggu selama antrean penuh, tetapi tidak sesudah `stop()`.
    /// `false` = tidak ada yang akan menerima lagi.
    fn deliver(&self, mut event: Event) -> bool {
        while self.running.load(Ordering::SeqCst) {
            match self.tx.try_send(event) {
                Ok(()) => return true,
                Err(TrySendError::Full(back)) => {
                    event = back;
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(TrySendError::Disconnected(_)) => break,
            }
        }
        false
    }
}

fn control_loop(
    mut control: TlsStream,
    disconnect: &Disconnect,
    rtt_us: &AtomicI64,
    offset_us: &AtomicI64,
    last_pong_us: &AtomicI64,
    samples: &Mutex<Vec<(i64, i64)>>,
) {
    while disconnect.running.load(Ordering::SeqCst) {
        let message = match read_frame(&mut control) {
            Ok(m) => m,
            Err(_) => {
                disconnect.report("control connection closed");
                return;
            }
        };
        let event = match message {
            Message::Pong {
                client_time_us,
                host_time_us,
                ..
            } => {
                let now = now_us();
                last_pong_us.store(now, Ordering::Relaxed);
                let sent = client_time_us as i64;
                let rtt = now - sent;
                // Gaya NTP: HP mencap host_time_us kira-kira di tengah perjalanan pulang-pergi.
                let offset = host_time_us as i64 - (sent + now) / 2;
                let mut window = samples
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                window.push((rtt, offset));
                if window.len() > 20 {
                    window.remove(0);
                }
                // Sampel dengan RTT terkecil punya asimetri antrean terkecil.
                if let Some(&(best_rtt, best_off)) = window.iter().min_by_key(|s| s.0) {
                    rtt_us.store(best_rtt, Ordering::Relaxed);
                    offset_us.store(best_off, Ordering::Relaxed);
                }
                continue;
            }
            Message::Stats {
                frames_encoded,
                bytes_sent,
                frames_dropped,
            } => Event::Stats {
                frames_encoded,
                bytes_sent,
                frames_dropped,
            },
            Message::ProbeAck {
                probe_id,
                host_time_us,
            } => Event::ProbeAck {
                probe_id,
                host_time_us,
            },
            Message::ClipboardText(t) => Event::ClipboardText(t),
            Message::ClipboardState { active, message } => {
                Event::ClipboardState { active, message }
            }
            Message::Error { code, message } => Event::HostError { code, message },
            Message::RelayResult(status) => Event::RelayResult(status),
            _ => continue, // tipe lain/tak dikenal dilewati (kompatibilitas maju)
        };
        if !disconnect.deliver(event) {
            return; // berhenti, atau penerima sudah tidak ada
        }
    }
}

fn video_loop(mut video: TlsStream, disconnect: &Disconnect) {
    while disconnect.running.load(Ordering::SeqCst) {
        let mut header = [0u8; VideoHeader::SIZE];
        if video.read_exact(&mut header).is_err() {
            disconnect.report("video connection closed");
            return;
        }
        let h = match VideoHeader::decode(&header) {
            Ok(h) => h,
            Err(_) => {
                disconnect.report("video packet too large");
                return;
            }
        };
        let mut data = vec![0u8; h.length as usize];
        if video.read_exact(&mut data).is_err() {
            disconnect.report("video connection closed");
            return;
        }
        let packet = VideoPacket {
            kind: h.kind,
            keyframe: h.keyframe,
            pts_us: h.pts_us,
            received_us: now_us(),
            data,
        };
        if !disconnect.deliver(Event::Video(packet)) {
            return;
        }
    }
}

fn ping_loop(mut writer: TlsWriter, disconnect: &Disconnect, last_pong_us: &AtomicI64) {
    let mut seq = 0u32;
    while disconnect.running.load(Ordering::SeqCst) {
        if now_us() - last_pong_us.load(Ordering::Relaxed) > 5_000_000 {
            disconnect.report("heartbeat timeout");
            return;
        }
        seq += 1;
        let ping = Message::Ping {
            seq,
            client_time_us: now_us() as u64,
        };
        if send(&mut writer, &ping).is_err() {
            return;
        }
        // Lebih rapat di awal agar offset jam cepat stabil.
        let ticks = if seq < 10 { 1 } else { 5 };
        for _ in 0..ticks {
            if !disconnect.running.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
