//! Audio HP -> laptop (PROTOCOL.md "Audio", ADR-012). Berjalan di thread sendiri; kegagalan hanya
//! mengubah status, desktop tetap tersambung.

mod opus;
mod wasapi;

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use link_proto::{Attach, AudioConfig, AudioHeader, AudioKind, Stream};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

pub use opus::OpusDecoder;
pub use wasapi::WasapiOutput;

use crate::error::{Error, Result};
use crate::link::{DataChannel, LinkSender, now_us};
use crate::tls::{TlsStream, TlsWriter};

fn off() -> &'static str {
    crate::lang::tr("Audio nonaktif", "Audio off")
}
fn on() -> &'static str {
    crate::lang::tr("Audio laptop aktif", "Laptop audio on")
}

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    status: Mutex<String>,
    socket: Mutex<Option<TlsWriter>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    fn set(&self, status: impl Into<String>) {
        *lock(&self.status) = status.into();
    }
}

pub struct AudioClient {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl Default for AudioClient {
    fn default() -> Self {
        let shared = Arc::new(Shared::default());
        shared.set(off());
        Self {
            shared,
            worker: None,
        }
    }
}

impl AudioClient {
    pub fn status(&self) -> String {
        lock(&self.shared.status).clone()
    }

    pub fn start(&mut self, channel: DataChannel, clock: LinkSender) {
        self.stop();
        self.shared.stop.store(false, Ordering::SeqCst);
        self.shared
            .set(crate::lang::tr("Audio: menghubungkan", "Audio: connecting"));
        let shared = Arc::clone(&self.shared);
        let spawned = std::thread::Builder::new()
            .name("deskpal-audio".into())
            .spawn(move || {
                // SAFETY: dipasangkan dengan CoUninitialize di akhir thread ini.
                let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                if let Err(e) = run(&shared, &channel, &clock)
                    && !shared.stop.load(Ordering::SeqCst)
                {
                    println!("audio: {e}");
                    shared.set(crate::trf!(
                        "Audio tidak tersedia: {e}",
                        "Audio unavailable: {e}"
                    ));
                }
                *lock(&shared.socket) = None;
                if com.is_ok() {
                    // SAFETY: CoInitializeEx di atas berhasil; objek audio sudah dibuang.
                    unsafe { CoUninitialize() };
                }
            });
        match spawned {
            Ok(worker) => self.worker = Some(worker),
            Err(e) => self.shared.set(crate::trf!(
                "Audio tidak tersedia: {e}",
                "Audio unavailable: {e}"
            )),
        }
    }

    /// Menutup soket audio (HP berhenti merekam) dan menunggu thread.
    pub fn stop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        if let Some(socket) = lock(&self.shared.socket).as_ref() {
            socket.shutdown();
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        self.shared.set(off());
    }
}

impl Drop for AudioClient {
    fn drop(&mut self) {
        self.stop();
    }
}

fn read_packet(stream: &mut TlsStream) -> Result<(AudioHeader, Vec<u8>)> {
    let closed = |_| Error::Refused("koneksi audio ditutup".into());
    let mut header = [0u8; AudioHeader::SIZE];
    stream.read_exact(&mut header).map_err(closed)?;
    let header = AudioHeader::decode(&header)?;
    let mut payload = vec![0u8; header.length as usize];
    stream.read_exact(&mut payload).map_err(closed)?;
    Ok((header, payload))
}

fn run(shared: &Shared, channel: &DataChannel, clock: &LinkSender) -> Result<()> {
    let mut stream = channel.open(Duration::from_secs(5))?;
    let mut writer = stream.writer();
    {
        let mut socket = lock(&shared.socket);
        if shared.stop.load(Ordering::SeqCst) {
            return Ok(());
        }
        *socket = Some(writer.clone());
    }
    writer.write_all(
        &Attach {
            session_id: channel.session_id,
            stream: Stream::Audio,
        }
        .encode(),
    )?;
    stream.set_read_timeout(None)?;

    let mut pipeline: Option<(opus::OpusDecoder, wasapi::WasapiOutput)> = None;
    while !shared.stop.load(Ordering::SeqCst) {
        let (header, payload) = read_packet(&mut stream)?;
        match header.kind {
            AudioKind::Error => {
                return Err(Error::Refused(
                    String::from_utf8_lossy(&payload).into_owned(),
                ));
            }
            AudioKind::Config => {
                if pipeline.is_some() {
                    return Err(Error::Protocol("konfigurasi audio ganda".into()));
                }
                let config = AudioConfig::decode(&payload)?;
                pipeline = Some((OpusDecoder::new(&config.opus_head)?, WasapiOutput::new()?));
                shared.set(on());
            }
            AudioKind::Opus => {
                let Some((decoder, output)) = &mut pipeline else {
                    return Err(Error::Protocol("audio diterima sebelum konfigurasi".into()));
                };
                let pts = header.pts_us as i64;
                let pcm = decoder.decode(&payload, pts)?;
                if clock.rtt_us() > 0 {
                    let age = now_us() - (pts - clock.clock_offset_us());
                    if age + i64::from(output.queued_frames()) * 1_000_000 / 48_000 > 120_000 {
                        output.discard();
                    }
                    if age > 100_000 {
                        continue; // terlambat: tidak diputar
                    }
                }
                output.write(&pcm, &|| shared.stop.load(Ordering::SeqCst))?;
            }
        }
    }
    Ok(())
}
