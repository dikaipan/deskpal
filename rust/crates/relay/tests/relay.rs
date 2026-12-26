//! Relay lewat TLS sungguhan di loopback: HP dan laptop tiruan.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use link_proto::relay::{DeviceId, Hello, Key, TICKET_LEN, Ticket, host_msg, role, status, stream};
use relay::store::{self, Enrolled};
use relay::{Limits, Server};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, RootCertStore};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

type Conn = TlsStream<TcpStream>;

fn cert(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/certs")
        .join(name)
}

struct Fixture {
    server: Server,
    devices: PathBuf,
    phone: Enrolled,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.devices);
    }
}

fn limits() -> Limits {
    Limits {
        answer: Duration::from_secs(2),
        reload: Duration::from_millis(50),
        // Semua klien tes berasal dari 127.0.0.1.
        failures_per_ip: 100,
        ..Limits::default()
    }
}

async fn fixture(limits: Limits) -> Fixture {
    let devices = std::env::temp_dir().join(format!(
        "deskpal-relay-test-{}",
        store::to_hex(&store::random::<8>().unwrap())
    ));
    let phone = store::enroll(&devices, "HP tes").unwrap();
    let tls = relay::tls_config(&cert("leaf.pem"), &cert("leaf.key")).unwrap();
    let address: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let server = relay::start(address, tls, devices.clone(), limits)
        .await
        .unwrap();
    Fixture {
        server,
        devices,
        phone,
    }
}

impl Fixture {
    async fn connect(&self, role: u8, device: DeviceId, key: Key, extra: &[u8]) -> Conn {
        let mut roots = RootCertStore::empty();
        roots
            .add(CertificateDer::from_pem_file(cert("ca.pem")).unwrap())
            .unwrap();
        let config = ClientConfig::builder_with_provider(Arc::new(store::provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let tcp = TcpStream::connect(self.server.address).await.unwrap();
        let mut conn = TlsConnector::from(Arc::new(config))
            .connect(ServerName::try_from("localhost").unwrap(), tcp)
            .await
            .unwrap();
        let mut bytes = Hello { role, device, key }.encode().to_vec();
        bytes.extend_from_slice(extra);
        conn.write_all(&bytes).await.unwrap();
        conn.flush().await.unwrap();
        conn
    }

    async fn register(&self) -> Conn {
        let mut host = self
            .connect(role::HOST, self.phone.device, self.phone.host_key, &[])
            .await;
        assert_eq!(read_status(&mut host).await, status::OK);
        host
    }

    async fn dial(&self, wanted: u8) -> Conn {
        self.connect(
            role::DIAL,
            self.phone.device,
            self.phone.dial_key,
            &[wanted],
        )
        .await
    }

    async fn answer(&self, ticket: Ticket) -> Conn {
        self.connect(
            role::ACCEPT,
            self.phone.device,
            self.phone.host_key,
            &ticket,
        )
        .await
    }

    /// Satu aliran lengkap: (ujung laptop, ujung HP).
    async fn pipe(&self, host: &mut Conn, wanted: u8) -> (Conn, Conn) {
        let mut laptop = self.dial(wanted).await;
        let (ticket, asked) = read_open(host).await;
        assert_eq!(asked, wanted);
        let mut phone = self.answer(ticket).await;
        assert_eq!(read_status(&mut phone).await, status::OK);
        assert_eq!(read_status(&mut laptop).await, status::OK);
        (laptop, phone)
    }
}

async fn read_status(conn: &mut Conn) -> u8 {
    timeout(Duration::from_secs(5), conn.read_u8())
        .await
        .expect("relay tidak menjawab")
        .expect("koneksi ditutup tanpa status")
}

async fn read_open(host: &mut Conn) -> (Ticket, u8) {
    assert_eq!(read_status(host).await, host_msg::OPEN);
    let mut ticket = [0; TICKET_LEN];
    host.read_exact(&mut ticket).await.unwrap();
    (ticket, host.read_u8().await.unwrap())
}

/// Benar bila koneksi berakhir (EOF atau error) dalam batas waktu.
async fn closed(conn: &mut Conn) -> bool {
    let mut byte = [0; 1];
    matches!(
        timeout(Duration::from_secs(5), conn.read(&mut byte)).await,
        Ok(Ok(0) | Err(_))
    )
}

async fn roundtrip(from: &mut Conn, to: &mut Conn, data: &[u8]) {
    let mut received = vec![0; data.len()];
    let send = async {
        from.write_all(data).await.unwrap();
        from.flush().await.unwrap();
    };
    let receive = async {
        to.read_exact(&mut received).await.unwrap();
    };
    timeout(Duration::from_secs(10), async {
        tokio::join!(send, receive);
    })
    .await
    .expect("data tidak sampai");
    assert!(received == data, "data berubah di pipa");
}

#[tokio::test]
async fn pipes_bytes_both_ways_on_every_stream() {
    let fixture = fixture(limits()).await;
    let mut host = fixture.register().await;
    let big: Vec<u8> = (0..1_000_000u32).map(|i| i as u8).collect();
    let mut open = Vec::new();
    for wanted in [stream::CONTROL, stream::VIDEO, stream::AUDIO] {
        let (mut laptop, mut phone) = fixture.pipe(&mut host, wanted).await;
        roundtrip(&mut laptop, &mut phone, b"dari laptop").await;
        roundtrip(&mut phone, &mut laptop, &big).await;
        open.push((laptop, phone));
    }
    // Menutup satu ujung sampai ke ujung lain.
    let (mut laptop, mut phone) = open.pop().unwrap();
    laptop.shutdown().await.unwrap();
    assert!(closed(&mut phone).await);
}

#[tokio::test]
async fn rejects_wrong_or_swapped_keys() {
    let fixture = fixture(limits()).await;
    let phone = &fixture.phone;
    for (role, device, key) in [
        (role::HOST, phone.device, [0; 32]),
        (role::HOST, phone.device, phone.dial_key),
        (role::DIAL, phone.device, phone.host_key),
        (role::DIAL, [1; 16], phone.dial_key),
    ] {
        let mut conn = fixture.connect(role, device, key, &[stream::CONTROL]).await;
        assert_eq!(read_status(&mut conn).await, status::UNAUTHORIZED);
    }
}

#[tokio::test]
async fn blocks_an_address_after_repeated_failures() {
    let fixture = fixture(Limits {
        failures_per_ip: 3,
        ..limits()
    })
    .await;
    for _ in 0..3 {
        let mut conn = fixture
            .connect(role::HOST, fixture.phone.device, [0; 32], &[])
            .await;
        assert_eq!(read_status(&mut conn).await, status::UNAUTHORIZED);
    }
    // Kunci yang benar pun ditolak sampai jendela waktunya lewat.
    let mut conn = fixture
        .connect(
            role::HOST,
            fixture.phone.device,
            fixture.phone.host_key,
            &[],
        )
        .await;
    assert_eq!(read_status(&mut conn).await, status::LIMIT);
}

#[tokio::test]
async fn offline_phone_unknown_stream_and_silent_phone() {
    let fixture = fixture(limits()).await;
    let mut laptop = fixture.dial(stream::CONTROL).await;
    assert_eq!(read_status(&mut laptop).await, status::OFFLINE);

    let mut host = fixture.register().await;
    let mut laptop = fixture.dial(9).await;
    assert_eq!(read_status(&mut laptop).await, status::BAD_REQUEST);

    let mut laptop = fixture.dial(stream::CONTROL).await;
    let (ticket, _) = read_open(&mut host).await;
    assert_eq!(read_status(&mut laptop).await, status::TIMEOUT);
    // Tiket yang terlambat tidak berlaku lagi.
    let mut phone = fixture.answer(ticket).await;
    assert_eq!(read_status(&mut phone).await, status::TIMEOUT);
}

#[tokio::test]
async fn limits_streams_per_phone_and_frees_them() {
    let fixture = fixture(Limits {
        pipes_per_device: 1,
        ..limits()
    })
    .await;
    let mut host = fixture.register().await;
    let (mut laptop, mut phone) = fixture.pipe(&mut host, stream::CONTROL).await;
    let mut second = fixture.dial(stream::VIDEO).await;
    assert_eq!(read_status(&mut second).await, status::LIMIT);

    laptop.shutdown().await.unwrap();
    assert!(closed(&mut phone).await);
    phone.shutdown().await.unwrap();
    sleep(Duration::from_millis(200)).await;
    fixture.pipe(&mut host, stream::VIDEO).await;
}

#[tokio::test]
async fn a_silent_other_end_does_not_hold_the_slot() {
    let fixture = fixture(Limits {
        pipes_per_device: 1,
        linger: Duration::from_millis(300),
        ..limits()
    })
    .await;
    let mut host = fixture.register().await;
    let (mut laptop, mut phone) = fixture.pipe(&mut host, stream::CONTROL).await;
    // HP menutup; laptop diam saja (seperti jaringan yang hilang mendadak).
    phone.shutdown().await.unwrap();
    assert!(closed(&mut laptop).await);
    sleep(Duration::from_millis(600)).await;
    fixture.pipe(&mut host, stream::CONTROL).await;
}

#[tokio::test]
async fn newer_registration_replaces_the_old_one() {
    let fixture = fixture(limits()).await;
    let mut old = fixture.register().await;
    let mut new = fixture.register().await;
    assert!(closed(&mut old).await);
    fixture.pipe(&mut new, stream::CONTROL).await;
}

#[tokio::test]
async fn ping_keeps_the_phone_registered_and_silence_drops_it() {
    let fixture = fixture(Limits {
        host_idle: Duration::from_millis(600),
        ..limits()
    })
    .await;
    let mut host = fixture.register().await;
    for _ in 0..4 {
        sleep(Duration::from_millis(250)).await;
        host.write_all(&[host_msg::PING]).await.unwrap();
        host.flush().await.unwrap();
        assert_eq!(read_status(&mut host).await, host_msg::PONG);
    }
    assert!(closed(&mut host).await);
    let mut laptop = fixture.dial(stream::CONTROL).await;
    assert_eq!(read_status(&mut laptop).await, status::OFFLINE);
}

#[tokio::test]
async fn idle_pipe_is_closed() {
    let fixture = fixture(Limits {
        pipe_idle: Duration::from_millis(300),
        ..limits()
    })
    .await;
    let mut host = fixture.register().await;
    let (mut laptop, mut phone) = fixture.pipe(&mut host, stream::CONTROL).await;
    assert!(closed(&mut laptop).await);
    assert!(closed(&mut phone).await);
}

#[tokio::test]
async fn revoking_cuts_running_sessions() {
    let fixture = fixture(limits()).await;
    let mut host = fixture.register().await;
    let (mut laptop, mut phone) = fixture.pipe(&mut host, stream::VIDEO).await;
    assert!(store::revoke(&fixture.devices, &fixture.phone.device).unwrap());
    assert!(closed(&mut host).await);
    assert!(closed(&mut laptop).await);
    assert!(closed(&mut phone).await);
    let mut again = fixture.dial(stream::CONTROL).await;
    assert_eq!(read_status(&mut again).await, status::UNAUTHORIZED);
}
