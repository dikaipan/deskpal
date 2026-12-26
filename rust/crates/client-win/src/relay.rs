//! Jalan ke HP lewat relay internet (R7, protocol/RELAY.md).
//!
//! Jembatan di loopback: tiap koneksi ke port lokal diteruskan lewat satu aliran relay. Sesi
//! Deskpal Link di atasnya tidak berubah, jadi TLS dan pin sidik jari HP tetap end-to-end.

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use link_proto::relay::{Code, Hello, role, status, stream};
use link_security::{sha256, to_hex};

use crate::cert::ClientCert;
use crate::error::{Error, Result};
use crate::link::tcp_connect;
use crate::tls::TlsStream;

/// Termasuk waktu HP menjawab panggilan (batas relay 10 detik).
const DIAL_TIMEOUT: Duration = Duration::from_secs(15);

type LastError = Arc<Mutex<Option<String>>>;

/// Port loopback untuk control, video/file, dan audio. Berhenti menerima saat dijatuhkan.
pub struct Bridge {
    pub control_port: u16,
    pub video_port: u16,
    pub audio_port: u16,
    stop: Arc<AtomicBool>,
    last_error: LastError,
}

impl Bridge {
    pub fn start(code: Code, cert: Arc<ClientCert>) -> Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let last_error: LastError = Arc::default();
        let mut bridge = Self {
            control_port: 0,
            video_port: 0,
            audio_port: 0,
            stop: Arc::clone(&stop),
            last_error: Arc::clone(&last_error),
        };
        for wanted in [stream::CONTROL, stream::VIDEO, stream::AUDIO] {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            let port = listener.local_addr()?.port();
            match wanted {
                stream::CONTROL => bridge.control_port = port,
                stream::VIDEO => bridge.video_port = port,
                _ => bridge.audio_port = port,
            }
            let (code, cert) = (code.clone(), Arc::clone(&cert));
            let (stop, errors) = (Arc::clone(&stop), Arc::clone(&last_error));
            std::thread::Builder::new()
                .name("deskpal-relay".into())
                .spawn(move || {
                    for local in listener.incoming() {
                        if stop.load(Ordering::Acquire) {
                            break;
                        }
                        let Ok(local) = local else { continue };
                        let (code, cert) = (code.clone(), Arc::clone(&cert));
                        let errors = Arc::clone(&errors);
                        std::thread::spawn(move || match dial(&code, &cert, wanted) {
                            Ok(remote) => pipe(local, remote),
                            Err(e) => {
                                *errors.lock().unwrap_or_else(PoisonError::into_inner) =
                                    Some(e.to_string());
                                let _ = local.shutdown(Shutdown::Both);
                            }
                        });
                    }
                })?;
        }
        Ok(bridge)
    }

    /// Alasan relay menolak, bila ada sejak pemanggilan terakhir.
    pub fn take_error(&self) -> Option<String> {
        self.last_error
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        // Satu koneksi kosong membangunkan tiap thread penerima.
        for port in [self.control_port, self.video_port, self.audio_port] {
            if port != 0 {
                let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, port));
            }
        }
    }
}

fn explain(code: u8) -> &'static str {
    match code {
        status::UNAUTHORIZED => crate::lang::tr(
            "Kode laptop ditolak server. Akses mungkin sudah dicabut.",
            "The server rejected the laptop code. Access may have been revoked.",
        ),
        status::OFFLINE => crate::lang::tr(
            "HP tidak aktif di internet. Periksa saklar \"Remote lewat internet\" di HP.",
            "The phone is not online. Check the \"Remote over the internet\" switch on the phone.",
        ),
        status::LIMIT => crate::lang::tr(
            "Server membatasi sambungan. Coba lagi satu menit lagi.",
            "The server is limiting connections. Try again in a minute.",
        ),
        status::TIMEOUT => crate::lang::tr(
            "HP tidak menjawab panggilan dari server.",
            "The phone did not answer the server's call.",
        ),
        _ => crate::lang::tr(
            "Server menolak sambungan (versi tidak cocok).",
            "The server refused the connection (version mismatch).",
        ),
    }
}

/// TLS ke relay (sertifikat di-pin), hello, lalu menunggu HP menjawab.
fn dial(code: &Code, cert: &ClientCert, wanted: u8) -> Result<TlsStream> {
    let tcp = tcp_connect(&code.host, code.port, DIAL_TIMEOUT).map_err(|e| {
        Error::Refused(crate::trf!(
            "Internet: server tidak terjangkau. {e}",
            "Internet: server unreachable. {e}"
        ))
    })?;
    let mut remote = TlsStream::connect(tcp, &code.host, cert)?;
    if sha256(&[remote.peer_certificate()])? != code.pin {
        return Err(Error::Refused(format!(
            "Internet: sertifikat server {} tidak sama dengan yang ada di kode (sidik jari {}). Ditolak.",
            code.host,
            &to_hex(&sha256(&[remote.peer_certificate()])?)[..16]
        )));
    }
    let mut hello = Hello {
        role: role::DIAL,
        device: code.device,
        key: code.key,
    }
    .encode()
    .to_vec();
    hello.push(wanted);
    remote.write_all(&hello)?;
    let mut answer = [0; 1];
    remote.read_exact(&mut answer)?;
    if answer[0] != status::OK {
        return Err(Error::Refused(format!("Internet: {}", explain(answer[0]))));
    }
    // Desktop statis atau audio diam boleh lama tanpa byte; heartbeat ada di dalam sesi.
    remote.set_read_timeout(None)?;
    Ok(remote)
}

fn forward(from: &mut dyn Read, to: &mut dyn Write) -> io::Result<()> {
    let mut buffer = vec![0; 16 * 1024];
    loop {
        match from.read(&mut buffer)? {
            0 => return Ok(()),
            n => to.write_all(&buffer[..n])?,
        }
    }
}

/// Meneruskan dua arah sampai salah satu ujung selesai, lalu menutup keduanya.
fn pipe(local: TcpStream, mut remote: TlsStream) {
    let _ = local.set_nodelay(true);
    let (Ok(mut from_local), Ok(mut to_local)) = (local.try_clone(), local.try_clone()) else {
        return;
    };
    let mut to_remote = remote.writer();
    let closer = remote.writer();
    let up = std::thread::spawn(move || {
        let _ = forward(&mut from_local, &mut to_remote);
        closer.shutdown();
    });
    let _ = forward(&mut remote, &mut to_local);
    let _ = local.shutdown(Shutdown::Both);
    let _ = up.join();
}

#[cfg(test)]
mod tests {
    use super::*;
    use link_proto::relay::LAPTOP_CODE;

    /// Butuh relay sungguhan dan HP tiruan: jalankan lewat `tools/scripts/r7-e2e.ps1`.
    #[test]
    #[ignore]
    fn bridge_reaches_the_phone_through_a_real_relay() {
        let text = std::env::var("DESKPAL_E2E_CODE").expect("DESKPAL_E2E_CODE");
        let code = Code::parse(LAPTOP_CODE, &text).expect("kode laptop");
        let suffix: [u8; 8] = link_security::random_bytes().unwrap();
        let key = format!("Deskpal temporary {}", to_hex(&suffix));
        let dir = std::env::temp_dir().join(format!("deskpal-relay-{}", to_hex(&suffix)));
        let cert =
            Arc::new(crate::identity::load_or_create_named(&dir, "CN=Deskpal test", &key).unwrap());

        let bridge = Bridge::start(code.clone(), Arc::clone(&cert)).unwrap();
        let big: Vec<u8> = (0..2_000_000u32).map(|i| (i % 251) as u8).collect();
        for (port, wanted) in [
            (bridge.control_port, stream::CONTROL),
            (bridge.video_port, stream::VIDEO),
            (bridge.audio_port, stream::AUDIO),
        ] {
            let mut socket = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(20)))
                .unwrap();
            let mut up = socket.try_clone().unwrap();
            let data = big.clone();
            let writer = std::thread::spawn(move || up.write_all(&data).unwrap());
            // HP tiruan membalas nomor aliran lalu menggemakan semua byte.
            let mut reply = vec![0; big.len() + 1];
            socket
                .read_exact(&mut reply)
                .unwrap_or_else(|e| panic!("aliran {wanted}: {e} {:?}", bridge.take_error()));
            assert_eq!(reply[0], wanted);
            assert!(reply[1..] == big, "data berubah di aliran {wanted}");
            writer.join().unwrap();
        }

        // Sertifikat relay yang tidak cocok dengan kode ditolak sebelum kunci dikirim.
        let wrong = Code {
            pin: [0; 32],
            ..code
        };
        let error = dial(&wrong, &cert, stream::CONTROL).err().expect("ditolak");
        assert!(error.to_string().contains("sertifikat"), "{error}");

        drop(bridge);
        ClientCert::delete_persisted_key(&key).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
