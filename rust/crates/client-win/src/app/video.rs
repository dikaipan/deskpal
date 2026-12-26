//! Thread video: mengambil peristiwa sesi, mendekode, dan menyerahkan frame terbaru ke thread UI.

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, AtomicU32, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::SetEvent;

use crate::link::{Event, LinkSender, host_error_text, now_us};
use crate::probe::LatencyProbe;
use crate::video::{DecodedFrame, H264Decoder, ProbeReader};

/// Tahap thread video, untuk mendiagnosis macet.
pub(super) const STAGES: [&str; 4] = [
    "menunggu jaringan",
    "mendekode",
    "membaca kotak probe",
    "menyerahkan frame",
];

#[derive(Default)]
pub(super) struct Stats {
    pub packets: AtomicU32,
    pub bytes: AtomicUsize,
    pub decoded: AtomicU32,
    pub decode_us_sum: AtomicI64,
    pub age_us_sum: AtomicI64,
    pub age_us_max: AtomicI64,
    pub host_encoded: AtomicU32,
    pub host_dropped: AtomicU32,
}

/// Mengapa sesi berakhir.
#[derive(Debug, Clone)]
pub(super) struct SessionEnd {
    pub reason: String,
    /// Koneksi putus (boleh disambung ulang), bukan kegagalan di laptop.
    pub network: bool,
}

/// Keadaan bersama thread video dan thread UI.
pub(super) struct VideoState {
    pub stats: Stats,
    latest: Mutex<Option<DecodedFrame>>,
    /// Alasan sesi berakhir; diisi sekali.
    ended: Mutex<Option<SessionEnd>>,
    pub stop: AtomicBool,
    pub stage: AtomicU8,
    pub stage_since_us: AtomicI64,
    /// Event Win32 yang membangunkan loop UI.
    wake: usize,
    /// Peristiwa untuk thread UI (clipboard).
    side: Mutex<Vec<Event>>,
}

impl VideoState {
    pub fn new(wake: HANDLE) -> Self {
        Self {
            stats: Stats::default(),
            latest: Mutex::new(None),
            ended: Mutex::new(None),
            stop: AtomicBool::new(false),
            stage: AtomicU8::new(0),
            stage_since_us: AtomicI64::new(now_us()),
            wake: wake.0 as usize,
            side: Mutex::new(Vec::new()),
        }
    }

    pub fn take_frame(&self) -> Option<DecodedFrame> {
        lock(&self.latest).take()
    }

    pub fn take_side_events(&self) -> Vec<Event> {
        std::mem::take(&mut lock(&self.side))
    }

    pub fn ended(&self) -> Option<SessionEnd> {
        lock(&self.ended).clone()
    }

    fn set_stage(&self, stage: u8) {
        self.stage.store(stage, Ordering::Relaxed);
        self.stage_since_us.store(now_us(), Ordering::Relaxed);
    }

    fn wake(&self) {
        // SAFETY: event dibuat thread UI dan baru ditutup setelah thread video di-join.
        let _ = unsafe { SetEvent(HANDLE(self.wake as *mut _)) };
    }

    fn end(&self, reason: String, network: bool) {
        lock(&self.ended).get_or_insert(SessionEnd { reason, network });
        self.wake();
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) struct VideoWorker {
    pub state: Arc<VideoState>,
    pub events: Receiver<Event>,
    /// Folder data, tempat undangan relay yang menunggu disimpan.
    pub data_dir: std::path::PathBuf,
    pub decoder: H264Decoder,
    pub sender: LinkSender,
    pub probe: Option<(Arc<LatencyProbe>, ProbeReader)>,
}

impl VideoWorker {
    pub fn run(mut self) {
        // SAFETY: dipasangkan dengan CoUninitialize di akhir thread ini.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        while !self.state.stop.load(Ordering::SeqCst) {
            let event = match self.events.recv_timeout(Duration::from_millis(100)) {
                Ok(e) => e,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            };
            match event {
                Event::Video(packet) => {
                    let stats = &self.state.stats;
                    stats.packets.fetch_add(1, Ordering::Relaxed);
                    stats.bytes.fetch_add(packet.data.len(), Ordering::Relaxed);
                    self.state.set_stage(1);
                    let (state, sender, probe) = (&self.state, &self.sender, &self.probe);
                    let result = self.decoder.decode(&packet, &mut |frame| {
                        on_frame(state, sender, probe.as_ref(), frame);
                    });
                    self.state.set_stage(0);
                    if let Err(e) = result {
                        self.state.end(format!("dekoder gagal: {e}"), false);
                        break;
                    }
                }
                Event::Stats {
                    frames_encoded,
                    frames_dropped,
                    ..
                } => {
                    let stats = &self.state.stats;
                    stats.host_encoded.store(frames_encoded, Ordering::Relaxed);
                    stats.host_dropped.store(frames_dropped, Ordering::Relaxed);
                }
                Event::ProbeAck {
                    probe_id,
                    host_time_us,
                } => {
                    if let Some((probe, _)) = &self.probe {
                        probe.on_ack(probe_id, host_time_us, self.sender.clock_offset_us());
                    }
                }
                Event::HostError { code, message } => {
                    println!("{}", host_error_text(code, &message));
                }
                Event::RelayResult(status) => crate::invite::answered(&self.data_dir, status),
                Event::Disconnected(reason) => {
                    self.state.end(reason, true);
                    break;
                }
                event @ (Event::ClipboardText(_) | Event::ClipboardState { .. }) => {
                    lock(&self.state.side).push(event);
                    self.state.wake();
                }
            }
        }
        drop(self.decoder);
        if com.is_ok() {
            // SAFETY: CoInitializeEx di atas berhasil.
            unsafe { CoUninitialize() };
        }
    }
}

fn on_frame(
    state: &VideoState,
    sender: &LinkSender,
    probe: Option<&(Arc<LatencyProbe>, ProbeReader)>,
    frame: DecodedFrame,
) {
    let stats = &state.stats;
    stats.decoded.fetch_add(1, Ordering::Relaxed);
    stats
        .decode_us_sum
        .fetch_add(frame.decoded_us - frame.received_us, Ordering::Relaxed);
    if sender.rtt_us() > 0 {
        // Tangkap (jam HP) -> terdekode (jam laptop), lewat perkiraan offset jam.
        let age = frame.decoded_us - (frame.pts_us - sender.clock_offset_us());
        stats.age_us_sum.fetch_add(age, Ordering::Relaxed);
        stats.age_us_max.fetch_max(age, Ordering::Relaxed);
    }
    if let Some((probe, reader)) = probe {
        state.set_stage(2);
        if let Some(luma) = reader.luma(&frame) {
            probe.on_frame_luma(luma, frame.decoded_us);
        }
    }
    state.set_stage(3);
    // Frame lama yang belum tampil dibuang di sini.
    *lock(&state.latest) = Some(frame);
    state.wake();
}
