//! Pengukur latensi klik -> frame terdekode (M3), sama dengan `LatencyProbe.cpp`.
//! Thread probe mengirim PROBE_CLICK; thread video melaporkan luma kotak uji tiap frame; frame
//! pertama dengan kotak yang sudah berbalik mengakhiri pengukuran.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use link_proto::Message;

use crate::link::now_us;

const TIMEOUT: Duration = Duration::from_secs(1);
const LUMA_THRESHOLD: i32 = 128;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Sample {
    id: u32,
    /// µs; `None` = hilang (kotak tidak berbalik sebelum batas waktu).
    decoded: Option<i64>,
    draw: Option<i64>,
    rtt_us: i64,
}

#[derive(Default)]
struct State {
    last_luma: Option<i32>,
    pending: bool,
    expect_white: bool,
    pending_id: u32,
    sent_us: i64,
    draw_client_us: Option<i64>,
    results: Vec<Sample>,
}

pub struct LatencyProbe {
    count: u32,
    warmup: Duration,
    state: Mutex<State>,
    changed: Condvar,
    finished: AtomicBool,
}

impl LatencyProbe {
    pub fn new(count: u32, warmup: Duration) -> Self {
        Self {
            count,
            warmup,
            state: Mutex::default(),
            changed: Condvar::new(),
            finished: AtomicBool::new(false),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn finished(&self) -> bool {
        self.finished.load(Ordering::SeqCst)
    }

    fn sleep(&self, duration: Duration, stop: &AtomicBool) {
        let guard = self.lock();
        let _ = self
            .changed
            .wait_timeout_while(guard, duration, |_| !stop.load(Ordering::SeqCst));
    }

    /// Membangunkan thread probe saat berhenti.
    pub fn wake(&self) {
        let _guard = self.lock();
        self.changed.notify_all();
    }

    /// Memblokir sampai semua probe selesai atau `stop`. `send` mengirim pesan ke HP;
    /// `rtt_us` membaca RTT terkini.
    pub fn run(&self, send: impl Fn(Message), rtt_us: impl Fn() -> i64, stop: &AtomicBool) {
        self.sleep(self.warmup, stop);
        // Jarak acak agar klik tidak terkunci ke fase vsync HP atau laptop (150–350 ms).
        let mut seed = 12345u32;
        for id in 1..=self.count {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            {
                let guard = self.lock();
                let (mut state, _) = self
                    .changed
                    .wait_timeout_while(guard, Duration::from_secs(2), |s| {
                        s.last_luma.is_none() && !stop.load(Ordering::SeqCst)
                    })
                    .unwrap_or_else(PoisonError::into_inner);
                let Some(luma) = state.last_luma else {
                    continue; // belum ada frame
                };
                state.pending = true;
                state.expect_white = luma <= LUMA_THRESHOLD; // kotak berbalik tiap klik
                state.pending_id = id;
                state.draw_client_us = None;
                state.sent_us = now_us();
            }
            send(Message::ProbeClick {
                probe_id: id,
                client_time_us: now_us() as u64,
            });
            let guard = self.lock();
            let (mut state, _) = self
                .changed
                .wait_timeout_while(guard, TIMEOUT, |s| {
                    s.pending && !stop.load(Ordering::SeqCst)
                })
                .unwrap_or_else(PoisonError::into_inner);
            let lost = state.pending;
            if lost {
                state.pending = false;
                if !stop.load(Ordering::SeqCst) {
                    state.results.push(Sample {
                        id,
                        decoded: None,
                        draw: None,
                        rtt_us: rtt_us(),
                    });
                }
            } else if let Some(last) = state.results.last_mut() {
                last.rtt_us = rtt_us();
            }
            drop(state);
            if lost {
                // Balikan yang terlambat bisa dikira milik probe berikutnya.
                self.sleep(Duration::from_millis(500), stop);
            }
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            self.sleep(
                Duration::from_millis(150 + u64::from((seed >> 16) % 201)),
                stop,
            );
        }
        self.finished.store(true, Ordering::SeqCst);
    }

    /// Thread video: luma kotak uji pada frame baru.
    pub fn on_frame_luma(&self, luma: i32, decoded_us: i64) {
        let mut state = self.lock();
        state.last_luma = Some(luma);
        if state.pending && (luma > LUMA_THRESHOLD) == state.expect_white {
            state.pending = false;
            let sample = Sample {
                id: state.pending_id,
                decoded: Some(decoded_us - state.sent_us),
                draw: state.draw_client_us.map(|d| d - state.sent_us),
                rtt_us: 0,
            };
            state.results.push(sample);
        }
        drop(state);
        self.changed.notify_all();
    }

    /// HP menggambar kotak pada `host_us` (jam HP).
    pub fn on_ack(&self, id: u32, host_us: u64, clock_offset_us: i64) {
        if clock_offset_us == 0 {
            return;
        }
        let draw = host_us as i64 - clock_offset_us;
        let mut state = self.lock();
        if state.pending && id == state.pending_id {
            state.draw_client_us = Some(draw);
            return;
        }
        let sent = state.sent_us;
        if let Some(last) = state.results.last_mut()
            && last.id == id
            && last.draw.is_none()
        {
            last.draw = Some(draw - sent); // ack tiba sesudah frame
        }
    }

    /// Satu baris kemajuan untuk overlay.
    pub fn status(&self) -> String {
        let state = self.lock();
        let ok: Vec<i64> = state.results.iter().filter_map(|r| r.decoded).collect();
        format!(
            "probe {}/{}  p50 {}  p95 {}{}",
            state.results.len(),
            self.count,
            ms(percentile(&ok, 0.50)),
            ms(percentile(&ok, 0.95)),
            if self.finished() { "  (selesai)" } else { "" }
        )
    }

    /// Isi CSV (kolom sama dengan client C++) dan ringkasan persentil.
    pub fn report(&self) -> (String, String) {
        let state = self.lock();
        let mut csv = String::from("probe_id,click_to_decoded_ms,click_to_host_draw_ms,rtt_ms\n");
        let (mut decoded, mut draw, mut lost) = (Vec::new(), Vec::new(), 0);
        for r in &state.results {
            let millis = |v: i64| format!("{:.6}", v as f64 / 1000.0);
            csv.push_str(&format!(
                "{},{},{},{}\n",
                r.id,
                r.decoded.map_or_else(|| "lost".into(), millis),
                r.draw.map(millis).unwrap_or_default(),
                r.rtt_us as f64 / 1000.0
            ));
            match r.decoded {
                Some(v) => decoded.push(v),
                None => lost += 1,
            }
            draw.extend(r.draw);
        }
        let summary = format!(
            "latency click->decoded (n={}, lost={lost}): p50 {}, p95 {}, p99 {}, max {} | \
             click->host draw p50 {}",
            decoded.len(),
            ms(percentile(&decoded, 0.50)),
            ms(percentile(&decoded, 0.95)),
            ms(percentile(&decoded, 0.99)),
            ms(percentile(&decoded, 1.0)),
            ms(percentile(&draw, 0.50)),
        );
        (csv, summary)
    }
}

/// Persentil terdekat (rumus sama dengan C++); `None` bila kosong.
fn percentile(values: &[i64], p: f64) -> Option<i64> {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let index = (p * sorted.len().checked_sub(1)? as f64 + 0.5) as usize;
    sorted.get(index.min(sorted.len() - 1)).copied()
}

fn ms(value: Option<i64>) -> String {
    value.map_or_else(|| "-".into(), |v| format!("{:.1} ms", v as f64 / 1000.0))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::mpsc::channel;

    use super::*;

    #[test]
    fn percentile_matches_cpp_rounding() {
        let v: Vec<i64> = (1..=100).rev().collect();
        assert_eq!(percentile(&v, 0.50), Some(51));
        assert_eq!(percentile(&v, 0.95), Some(95));
        assert_eq!(percentile(&v, 1.0), Some(100));
        assert_eq!(percentile(&[], 0.5), None);
    }

    #[test]
    fn measures_flips_of_the_probe_square() {
        let probe = Arc::new(LatencyProbe::new(3, Duration::ZERO));
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = channel();
        probe.on_frame_luma(0, now_us()); // frame pertama: kotak hitam
        let runner = std::thread::spawn({
            let (probe, stop) = (Arc::clone(&probe), Arc::clone(&stop));
            move || probe.run(move |m| tx.send(m).unwrap(), || 4000, &stop)
        });
        for i in 0..3 {
            let Ok(Message::ProbeClick { probe_id, .. }) = rx.recv() else {
                panic!("PROBE_CLICK diharapkan")
            };
            assert_eq!(probe_id, i + 1);
            std::thread::sleep(Duration::from_millis(5));
            probe.on_frame_luma(if i % 2 == 0 { 255 } else { 0 }, now_us());
        }
        runner.join().unwrap();
        assert!(probe.finished());
        let (csv, summary) = probe.report();
        assert_eq!(csv.lines().count(), 4);
        assert!(summary.contains("n=3, lost=0"), "{summary}");
    }
}
