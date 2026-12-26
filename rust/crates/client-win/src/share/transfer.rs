//! Kirim file ke Download HP: satu soket per file, antrean paling banyak 16.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use link_proto::{Attach, FileOffer, FileReply, MAX_FILE_SIZE, Stream, validate_file_name};

use crate::error::{Error, Result};
use crate::link::DataChannel;
use crate::tls::TlsWriter;

const CHUNK: usize = 65_536;
/// Laju paling tinggi agar video tidak tersendat.
const BYTES_PER_SECOND: u64 = 8 * 1024 * 1024;
const QUEUE_LIMIT: usize = 16;

fn read_reply(stream: &mut impl Read) -> Result<String> {
    let closed = |_| {
        Error::Refused(
            crate::lang::tr(
                "HP tidak menjawab pengiriman file",
                "The phone did not answer the file transfer",
            )
            .into(),
        )
    };
    let mut bytes = vec![0u8; 3];
    stream.read_exact(&mut bytes).map_err(closed)?;
    let length = usize::from(u16::from_le_bytes([bytes[1], bytes[2]]));
    if length > FileReply::MAX_MESSAGE {
        return Err(Error::Protocol("balasan file tidak valid".into()));
    }
    bytes.resize(3 + length, 0);
    stream.read_exact(&mut bytes[3..]).map_err(closed)?;
    let reply = FileReply::decode(&bytes)?;
    if reply.success {
        Ok(reply.message)
    } else {
        Err(Error::Refused(reply.message))
    }
}

/// Langkah 1–4 file drop sesudah ATTACH. Mengembalikan pesan sukses dari HP.
pub fn upload<S: Read + Write>(
    stream: &mut S,
    offer: &FileOffer,
    input: &mut impl Read,
    cancelled: &dyn Fn() -> bool,
    progress: &mut dyn FnMut(u64),
) -> Result<String> {
    if validate_file_name(&offer.name).is_err() || offer.size > MAX_FILE_SIZE {
        return Err(Error::Refused(
            crate::lang::tr(
                "nama file tidak valid atau ukuran melebihi 2 GiB",
                "invalid file name or larger than 2 GiB",
            )
            .into(),
        ));
    }
    stream.write_all(&offer.encode()?)?;
    read_reply(stream)?;
    let mut data = vec![0u8; CHUNK];
    let mut sent = 0u64;
    let start = Instant::now();
    while sent < offer.size && !cancelled() {
        let count = CHUNK.min(usize::try_from(offer.size - sent).unwrap_or(CHUNK));
        input.read_exact(&mut data[..count]).map_err(|_| {
            Error::Refused(
                crate::lang::tr(
                    "ukuran file berubah saat dikirim",
                    "the file size changed while sending",
                )
                .into(),
            )
        })?;
        stream.write_all(&(count as u32).to_le_bytes())?;
        stream.write_all(&data[..count])?;
        sent += count as u64;
        progress((sent * 100 / offer.size).min(99));
        let due = Duration::from_micros(sent * 1_000_000 / BYTES_PER_SECOND);
        std::thread::sleep(due.saturating_sub(start.elapsed()));
    }
    if cancelled() {
        return Err(Error::Refused(
            crate::lang::tr("pengiriman dibatalkan", "transfer cancelled").into(),
        ));
    }
    stream.write_all(&0u32.to_le_bytes())?;
    let message = read_reply(stream)?;
    progress(100);
    Ok(message)
}

#[derive(Default)]
struct State {
    queue: VecDeque<PathBuf>,
    status: String,
    socket: Option<TlsWriter>,
}

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    state: Mutex<State>,
    wake: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn status(&self, status: String) {
        self.lock().status = status;
    }
}

pub struct FileSender {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl FileSender {
    pub fn new(channel: DataChannel) -> Result<Self> {
        let shared = Arc::new(Shared::default());
        let worker = std::thread::Builder::new()
            .name("deskpal-file".into())
            .spawn({
                let shared = Arc::clone(&shared);
                move || run(&shared, &channel)
            })?;
        Ok(Self {
            shared,
            worker: Some(worker),
        })
    }

    pub fn status(&self) -> String {
        self.shared.lock().status.clone()
    }

    /// Berkas yang dijatuhkan ke jendela.
    pub fn queue(&self, files: Vec<PathBuf>) {
        let mut state = self.shared.lock();
        let room = QUEUE_LIMIT.saturating_sub(state.queue.len());
        state.status = if files.len() > room {
            crate::lang::tr(
                "Antrean dibatasi 16 file; sisanya tidak dikirim",
                "Queue limited to 16 files; the rest were not sent",
            )
            .into()
        } else {
            crate::lang::tr("File masuk antrean", "Files queued").into()
        };
        state.queue.extend(files.into_iter().take(room));
        self.shared.wake.notify_all();
    }
}

impl Drop for FileSender {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        if let Some(socket) = &self.shared.lock().socket {
            socket.shutdown();
        }
        self.shared.wake.notify_all();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn run(shared: &Shared, channel: &DataChannel) {
    loop {
        let path = {
            let mut state = shared.lock();
            loop {
                if shared.stop.load(Ordering::SeqCst) {
                    return;
                }
                if let Some(path) = state.queue.pop_front() {
                    break path;
                }
                state = shared
                    .wake
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        };
        if let Err(e) = send_file(shared, channel, &path) {
            println!("kirim file gagal: {e}");
            shared.status(crate::trf!("Pengiriman gagal: {e}", "Transfer failed: {e}"));
        }
        shared.lock().socket = None;
    }
}

fn send_file(shared: &Shared, channel: &DataChannel, path: &Path) -> Result<()> {
    let metadata = std::fs::metadata(path)?;
    if !metadata.is_file() {
        return Err(Error::Refused(
            crate::lang::tr(
                "pilih file biasa, bukan folder",
                "choose a regular file, not a folder",
            )
            .into(),
        ));
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| {
            Error::Refused(crate::lang::tr("nama file tidak valid", "invalid file name").into())
        })?
        .to_owned();
    let offer = FileOffer {
        name: name.clone(),
        size: metadata.len(),
    };
    let mut input = File::open(path)?;
    shared.status(crate::trf!(
        "Menghubungkan pengiriman: {name}",
        "Connecting transfer: {name}"
    ));
    let mut stream = channel.open(Duration::from_secs(15))?;
    let mut writer = stream.writer();
    {
        let mut state = shared.lock();
        if shared.stop.load(Ordering::SeqCst) {
            return Ok(());
        }
        state.socket = Some(writer.clone());
    }
    writer.write_all(
        &Attach {
            session_id: channel.session_id,
            stream: Stream::File,
        }
        .encode(),
    )?;
    let message = upload(
        &mut stream,
        &offer,
        &mut input,
        &|| shared.stop.load(Ordering::SeqCst),
        &mut |percent| shared.status(format!("{name}: {percent}%")),
    )?;
    shared.status(message);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Soket tiruan: balasan disiapkan di depan, tulisan dikumpulkan.
    struct Mock {
        replies: std::io::Cursor<Vec<u8>>,
        written: Vec<u8>,
    }

    impl Read for Mock {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.replies.read(buf)
        }
    }

    impl Write for Mock {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.written.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn mock(replies: &[(bool, &str)]) -> Mock {
        let bytes = replies
            .iter()
            .flat_map(|&(success, message)| {
                FileReply {
                    success,
                    message: message.into(),
                }
                .encode()
                .unwrap()
            })
            .collect();
        Mock {
            replies: std::io::Cursor::new(bytes),
            written: Vec::new(),
        }
    }

    fn offer(size: u64) -> FileOffer {
        FileOffer {
            name: "laporan.pdf".into(),
            size,
        }
    }

    #[test]
    fn sends_offer_chunks_and_terminator() {
        let data = vec![7u8; CHUNK + 10];
        let mut stream = mock(&[(true, "siap"), (true, "Tersimpan di Download")]);
        let mut seen = Vec::new();
        let message = upload(
            &mut stream,
            &offer(data.len() as u64),
            &mut &data[..],
            &|| false,
            &mut |p| seen.push(p),
        )
        .unwrap();
        assert_eq!(message, "Tersimpan di Download");
        assert_eq!(seen, [99, 99, 100]);
        let head = offer(data.len() as u64).encode().unwrap().len();
        assert_eq!(stream.written.len(), head + 4 + CHUNK + 4 + 10 + 4);
        assert_eq!(
            &stream.written[head..head + 4],
            &(CHUNK as u32).to_le_bytes()
        );
        assert!(stream.written.ends_with(&[0, 0, 0, 0]));
    }

    #[test]
    fn refusal_stops_before_any_data() {
        let mut stream = mock(&[(false, "penyimpanan penuh")]);
        let err = upload(
            &mut stream,
            &offer(5),
            &mut &b"12345"[..],
            &|| false,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(err.to_string().contains("penyimpanan penuh"), "{err}");
        assert_eq!(stream.written, offer(5).encode().unwrap());
    }

    #[test]
    fn shrunk_file_and_cancel_are_errors() {
        let mut stream = mock(&[(true, ""), (true, "")]);
        let short = upload(
            &mut stream,
            &offer(9),
            &mut &b"123"[..],
            &|| false,
            &mut |_| {},
        );
        assert!(short.is_err());
        let mut stream = mock(&[(true, "")]);
        let cancel = upload(
            &mut stream,
            &offer(3),
            &mut &b"123"[..],
            &|| true,
            &mut |_| {},
        );
        assert!(cancel.is_err());
    }
}
