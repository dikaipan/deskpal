//! Sesi tanpa tampilan (R2): menyambung, menulis aliran H.264 ke penyimpan, lalu berhenti.

use std::io::Write;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use link_proto::VideoKind;

use crate::cert::ClientCert;
use crate::error::{Error, Result};
use crate::link::{ConnectOptions, Event, LinkClient, Security, host_error_text};

/// Ringkasan sesi untuk laporan akhir.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Summary {
    pub session_id: u32,
    pub width: u16,
    pub height: u16,
    pub fps: Option<u16>,
    pub config_packets: u32,
    pub frames: u32,
    pub keyframes: u32,
    pub bytes: u64,
    /// RTT terkecil terakhir (µs); 0 = belum ada pong.
    pub rtt_us: i64,
    /// Alasan sesi berakhir lebih awal; `None` = durasi tercapai.
    pub disconnected: Option<String>,
}

/// Menjalankan sesi `duration` lamanya (atau sampai putus) dan menulis semua byte video
/// (config lalu frame, Annex-B apa adanya) ke `out`.
pub fn record(
    options: &ConnectOptions,
    cert: &ClientCert,
    security: &mut dyn Security,
    out: &mut dyn Write,
    duration: Duration,
    mut log: impl FnMut(&str),
) -> Result<Summary> {
    let (mut client, events) = LinkClient::connect(options, cert, security)?;
    let welcome = client.welcome().clone();
    log(&format!(
        "tersambung ke {} (sesi {}, {}x{}, {} fps, sidik jari HP {})",
        options.host,
        welcome.session_id,
        welcome.width,
        welcome.height,
        welcome.fps.unwrap_or(0),
        &client.host_fingerprint()[..16],
    ));
    let mut summary = Summary {
        session_id: welcome.session_id,
        width: welcome.width,
        height: welcome.height,
        fps: welcome.fps,
        ..Summary::default()
    };
    let deadline = Instant::now() + duration;
    let mut need_keyframe = true;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        let event = match events.recv_timeout(left) {
            Ok(e) => e,
            Err(RecvTimeoutError::Timeout) => break,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match event {
            Event::Video(packet) => {
                match packet.kind {
                    VideoKind::Config => summary.config_packets += 1,
                    VideoKind::Other(_) => continue, // jenis tak dikenal dilewati
                    VideoKind::Frame => {
                        // Berkas harus dapat diputar dari awal: buang frame sebelum keyframe pertama.
                        if need_keyframe && !packet.keyframe {
                            continue;
                        }
                        need_keyframe = false;
                        summary.frames += 1;
                        summary.keyframes += u32::from(packet.keyframe);
                    }
                }
                summary.bytes += packet.data.len() as u64;
                out.write_all(&packet.data)?;
            }
            Event::HostError { code, message } => log(&host_error_text(code, &message)),
            Event::Disconnected(reason) => {
                summary.disconnected = Some(reason);
                break;
            }
            Event::Stats { .. }
            | Event::ProbeAck { .. }
            | Event::ClipboardText(_)
            | Event::ClipboardState { .. }
            | Event::RelayResult(_) => {}
        }
    }
    summary.rtt_us = client.rtt_us();
    client.goodbye();
    client.stop();
    out.flush()?;
    if summary.frames == 0 && summary.disconnected.is_some() {
        return Err(Error::Protocol(format!(
            "sesi berakhir sebelum ada video: {}",
            summary.disconnected.as_deref().unwrap_or("")
        )));
    }
    Ok(summary)
}
