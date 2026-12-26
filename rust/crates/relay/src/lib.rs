//! Relay internet Deskpal: rendezvous + pipa byte buta. TLS mutual Deskpal Link
//! tetap end-to-end di dalam pipa (ADR-018, ADR-022, protocol/RELAY.md).
#![forbid(unsafe_code)]

pub mod store;

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use link_proto::relay::{
    DeviceId, HELLO_LEN, Hello, TICKET_LEN, Ticket, host_msg, role, status, stream,
};
use rustls::ServerConfig;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{Instant, sleep, sleep_until, timeout};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::server::TlsStream;

use store::{Entry, Registry};

type Stream = TlsStream<TcpStream>;

/// Batas yang melindungi relay dari penyalahgunaan.
#[derive(Debug, Clone)]
pub struct Limits {
    pub connections: usize,
    pub connections_per_ip: usize,
    /// Kegagalan autentikasi per alamat dalam `failure_window`.
    pub failures_per_ip: u32,
    pub failure_window: Duration,
    /// Aliran aktif atau menunggu per HP.
    pub pipes_per_device: usize,
    pub handshake: Duration,
    /// Waktu HP untuk menjawab panggilan.
    pub answer: Duration,
    /// Koneksi control HP tanpa PING dianggap mati.
    pub host_idle: Duration,
    /// Pipa tanpa satu byte pun ke arah mana pun ditutup.
    pub pipe_idle: Duration,
    /// Sisa waktu arah lain setelah satu arah berakhir.
    pub linger: Duration,
    /// Jeda pemeriksaan ulang berkas perangkat.
    pub reload: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            connections: 256,
            connections_per_ip: 32,
            failures_per_ip: 10,
            failure_window: Duration::from_secs(60),
            pipes_per_device: 8,
            handshake: Duration::from_secs(10),
            answer: Duration::from_secs(10),
            host_idle: Duration::from_secs(90),
            pipe_idle: Duration::from_secs(15 * 60),
            linger: Duration::from_secs(10),
            reload: Duration::from_secs(2),
        }
    }
}

struct Call {
    ticket: Ticket,
    stream: u8,
}

struct Waiting {
    device: DeviceId,
    /// Ke sini koneksi ACCEPT dari HP diserahkan.
    answer: oneshot::Sender<Stream>,
}

struct Host {
    serial: u64,
    calls: mpsc::Sender<Call>,
}

#[derive(Default)]
struct State {
    hosts: HashMap<DeviceId, Host>,
    waiting: HashMap<Ticket, Waiting>,
    pipes: HashMap<DeviceId, usize>,
    per_ip: HashMap<IpAddr, usize>,
    failures: HashMap<IpAddr, (u32, Instant)>,
    total: usize,
    serial: u64,
}

struct Relay {
    state: Mutex<State>,
    registry: watch::Receiver<Arc<Registry>>,
    limits: Limits,
}

/// Server yang sedang berjalan; dijatuhkan = berhenti menerima koneksi.
pub struct Server {
    pub address: SocketAddr,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

impl Server {
    /// Menunggu sampai listener mati (hanya bila terjadi kesalahan fatal).
    pub async fn wait(mut self) {
        if let Some(accept) = self.tasks.pop() {
            let _ = accept.await;
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

pub fn tls_config(certificate: &Path, key: &Path) -> io::Result<Arc<ServerConfig>> {
    let fail = |path: &Path, e: &dyn std::fmt::Display| {
        io::Error::other(format!("{}: {e}", path.display()))
    };
    let chain = CertificateDer::pem_file_iter(certificate)
        .and_then(|items| items.collect::<Result<Vec<_>, _>>())
        .map_err(|e| fail(certificate, &e))?;
    let private = PrivateKeyDer::from_pem_file(key).map_err(|e| fail(key, &e))?;
    let config = ServerConfig::builder_with_provider(Arc::new(store::provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(io::Error::other)?
        .with_no_client_auth()
        .with_single_cert(chain, private)
        .map_err(io::Error::other)?;
    Ok(Arc::new(config))
}

/// SHA-256 sertifikat server, untuk disematkan di kode sambungan.
pub fn certificate_pin(certificate: &Path) -> io::Result<[u8; 32]> {
    let first = CertificateDer::pem_file_iter(certificate)
        .and_then(|mut items| items.next().transpose())
        .map_err(|e| io::Error::other(format!("{}: {e}", certificate.display())))?;
    let der = first.ok_or_else(|| io::Error::other("berkas sertifikat kosong"))?;
    Ok(store::hash(&der))
}

fn load(path: &Path) -> Result<(String, Registry), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let registry = store::parse(&text)?;
    Ok((text, registry))
}

pub async fn start(
    listen: SocketAddr,
    tls: Arc<ServerConfig>,
    devices: PathBuf,
    limits: Limits,
) -> io::Result<Server> {
    let (mut text, registry) =
        load(&devices).map_err(|e| io::Error::other(format!("{}: {e}", devices.display())))?;
    let (publish, subscribe) = watch::channel(Arc::new(registry));
    let listener = TcpListener::bind(listen).await?;
    let address = listener.local_addr()?;
    let relay = Arc::new(Relay {
        state: Mutex::default(),
        registry: subscribe,
        limits: limits.clone(),
    });

    let reload = tokio::spawn(async move {
        loop {
            sleep(limits.reload).await;
            // Berkas yang rusak atau hilang sesaat tidak mengubah daftar yang berlaku.
            match load(&devices) {
                Ok((new_text, registry)) if new_text != text => {
                    text = new_text;
                    eprintln!("daftar perangkat dimuat ulang: {}", registry.len());
                    publish.send_replace(Arc::new(registry));
                }
                Ok(_) => {}
                Err(e) => eprintln!("daftar perangkat tidak dimuat: {e}"),
            }
        }
    });

    let acceptor = TlsAcceptor::from(tls);
    let accept = tokio::spawn(async move {
        loop {
            let (socket, peer) = match listener.accept().await {
                Ok(accepted) => accepted,
                Err(e) => {
                    // Mis. kehabisan descriptor; jangan berputar tanpa jeda.
                    eprintln!("accept gagal: {e}");
                    sleep(Duration::from_millis(200)).await;
                    continue;
                }
            };
            let Some(slot) = Slot::take(&relay, peer.ip()) else {
                continue;
            };
            let relay = relay.clone();
            let acceptor = acceptor.clone();
            tokio::spawn(async move {
                // Kesalahan per koneksi (TLS gagal, putus) biasa terjadi di internet.
                let _ = serve(&relay, acceptor, socket, peer.ip()).await;
                drop(slot);
            });
        }
    });

    Ok(Server {
        address,
        tasks: vec![reload, accept],
    })
}

/// Jatah koneksi; dikembalikan saat dijatuhkan.
struct Slot {
    relay: Arc<Relay>,
    ip: IpAddr,
}

impl Slot {
    fn take(relay: &Arc<Relay>, ip: IpAddr) -> Option<Self> {
        let mut state = relay.state.lock().unwrap();
        if state.total >= relay.limits.connections
            || state.per_ip.get(&ip).copied().unwrap_or(0) >= relay.limits.connections_per_ip
        {
            return None;
        }
        state.total += 1;
        *state.per_ip.entry(ip).or_default() += 1;
        Some(Self {
            relay: relay.clone(),
            ip,
        })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut state = self.relay.state.lock().unwrap();
        state.total -= 1;
        if let Some(count) = state.per_ip.get_mut(&self.ip) {
            *count -= 1;
            if *count == 0 {
                state.per_ip.remove(&self.ip);
            }
        }
    }
}

impl Relay {
    fn blocked(&self, ip: IpAddr) -> bool {
        let state = self.state.lock().unwrap();
        state.failures.get(&ip).is_some_and(|(count, since)| {
            *count >= self.limits.failures_per_ip && since.elapsed() < self.limits.failure_window
        })
    }

    fn record_failure(&self, ip: IpAddr) {
        let mut state = self.state.lock().unwrap();
        let window = self.limits.failure_window;
        state
            .failures
            .retain(|_, (_, since)| since.elapsed() < window);
        state.failures.entry(ip).or_insert((0, Instant::now())).0 += 1;
    }

    /// Entri perangkat bila kuncinya cocok dengan perannya.
    fn authorize(&self, hello: &Hello) -> Option<Entry> {
        let entry = *self.registry.borrow().get(&hello.device)?;
        let expected = if hello.role == role::DIAL {
            entry.dial_hash
        } else {
            entry.host_hash
        };
        // Yang dibandingkan adalah hash, jadi lama perbandingan tidak membocorkan kunci.
        (store::hash(&hello.key) == expected).then_some(entry)
    }
}

/// Selesai ketika perangkat dicabut atau kuncinya diganti.
async fn revoked(mut registry: watch::Receiver<Arc<Registry>>, device: DeviceId, entry: Entry) {
    let _ = registry
        .wait_for(|current| current.get(&device) != Some(&entry))
        .await;
}

async fn reply(socket: &mut Stream, code: u8) -> io::Result<()> {
    socket.write_all(&[code]).await?;
    socket.flush().await
}

async fn refuse(mut socket: Stream, code: u8) -> io::Result<()> {
    reply(&mut socket, code).await?;
    socket.shutdown().await
}

async fn serve(
    relay: &Relay,
    acceptor: TlsAcceptor,
    socket: TcpStream,
    ip: IpAddr,
) -> io::Result<()> {
    socket.set_nodelay(true)?;
    let deadline = Instant::now() + relay.limits.handshake;
    let late = |_| io::Error::from(io::ErrorKind::TimedOut);
    let mut socket = tokio::time::timeout_at(deadline, acceptor.accept(socket))
        .await
        .map_err(late)??;
    let mut bytes = [0; HELLO_LEN];
    tokio::time::timeout_at(deadline, socket.read_exact(&mut bytes))
        .await
        .map_err(late)??;

    if relay.blocked(ip) {
        return refuse(socket, status::LIMIT).await;
    }
    let Ok(hello) = Hello::decode(&bytes) else {
        relay.record_failure(ip);
        return refuse(socket, status::BAD_REQUEST).await;
    };
    let Some(entry) = relay.authorize(&hello) else {
        relay.record_failure(ip);
        return refuse(socket, status::UNAUTHORIZED).await;
    };
    let gone = revoked(relay.registry.clone(), hello.device, entry);

    match hello.role {
        role::HOST => {
            tokio::select! {
                result = host(relay, socket, hello.device) => result,
                () = gone => Ok(()),
            }
        }
        role::DIAL => {
            let mut wanted = [0; 1];
            tokio::time::timeout_at(deadline, socket.read_exact(&mut wanted))
                .await
                .map_err(late)??;
            tokio::select! {
                result = dial(relay, socket, hello.device, wanted[0]) => result,
                () = gone => Ok(()),
            }
        }
        _ => {
            let mut ticket = [0; TICKET_LEN];
            tokio::time::timeout_at(deadline, socket.read_exact(&mut ticket))
                .await
                .map_err(late)??;
            accept(relay, socket, hello.device, ticket).await
        }
    }
}

/// Menghapus pendaftaran HP, kecuali sudah diganti koneksi yang lebih baru.
struct Registration<'a> {
    relay: &'a Relay,
    device: DeviceId,
    serial: u64,
}

impl Drop for Registration<'_> {
    fn drop(&mut self) {
        let mut state = self.relay.state.lock().unwrap();
        if state
            .hosts
            .get(&self.device)
            .is_some_and(|host| host.serial == self.serial)
        {
            state.hosts.remove(&self.device);
        }
    }
}

async fn host(relay: &Relay, mut socket: Stream, device: DeviceId) -> io::Result<()> {
    let (calls, mut incoming) = mpsc::channel(relay.limits.pipes_per_device);
    let registration = {
        let mut state = relay.state.lock().unwrap();
        state.serial += 1;
        let serial = state.serial;
        // Pendaftaran lama (mis. HP pindah jaringan) digantikan: pengirimnya dijatuhkan,
        // sehingga tugas lamanya berakhir.
        state.hosts.insert(device, Host { serial, calls });
        Registration {
            relay,
            device,
            serial,
        }
    };
    reply(&mut socket, status::OK).await?;

    let (mut reader, mut writer) = tokio::io::split(socket);
    let mut ping = [0; 1];
    let idle = sleep(relay.limits.host_idle);
    tokio::pin!(idle);
    loop {
        tokio::select! {
            read = reader.read(&mut ping) => {
                if read? == 0 || ping[0] != host_msg::PING {
                    break;
                }
                idle.as_mut().reset(Instant::now() + relay.limits.host_idle);
                writer.write_all(&[host_msg::PONG]).await?;
                writer.flush().await?;
            }
            call = incoming.recv() => {
                let Some(call) = call else { break };
                let mut message = [0; 2 + TICKET_LEN];
                message[0] = host_msg::OPEN;
                message[1..=TICKET_LEN].copy_from_slice(&call.ticket);
                message[TICKET_LEN + 1] = call.stream;
                writer.write_all(&message).await?;
                writer.flush().await?;
            }
            () = &mut idle => break,
        }
    }
    drop(registration);
    Ok(())
}

/// Jatah pipa per HP dan tiket yang menunggu; dibersihkan saat dijatuhkan.
struct Pipe<'a> {
    relay: &'a Relay,
    device: DeviceId,
    ticket: Ticket,
}

impl Drop for Pipe<'_> {
    fn drop(&mut self) {
        let mut state = self.relay.state.lock().unwrap();
        state.waiting.remove(&self.ticket);
        if let Some(count) = state.pipes.get_mut(&self.device) {
            *count -= 1;
            if *count == 0 {
                state.pipes.remove(&self.device);
            }
        }
    }
}

async fn dial(relay: &Relay, mut socket: Stream, device: DeviceId, wanted: u8) -> io::Result<()> {
    if !(stream::CONTROL..=stream::AUDIO).contains(&wanted) {
        return refuse(socket, status::BAD_REQUEST).await;
    }
    let ticket: Ticket = store::random()?;
    let (answer, answered) = oneshot::channel();
    let claimed = {
        let mut state = relay.state.lock().unwrap();
        let calls = state.hosts.get(&device).map(|host| host.calls.clone());
        match calls {
            None => Err(status::OFFLINE),
            Some(_)
                if state.pipes.get(&device).copied().unwrap_or(0)
                    >= relay.limits.pipes_per_device =>
            {
                Err(status::LIMIT)
            }
            Some(calls) => {
                *state.pipes.entry(device).or_default() += 1;
                state.waiting.insert(ticket, Waiting { device, answer });
                Ok((
                    calls,
                    Pipe {
                        relay,
                        device,
                        ticket,
                    },
                ))
            }
        }
    };
    let (calls, _pipe) = match claimed {
        Ok(claimed) => claimed,
        Err(code) => return refuse(socket, code).await,
    };
    if calls
        .try_send(Call {
            ticket,
            stream: wanted,
        })
        .is_err()
    {
        return refuse(socket, status::OFFLINE).await;
    }
    let Ok(Ok(mut phone)) = timeout(relay.limits.answer, answered).await else {
        return refuse(socket, status::TIMEOUT).await;
    };
    reply(&mut phone, status::OK).await?;
    reply(&mut socket, status::OK).await?;
    splice(socket, phone, relay.limits.pipe_idle, relay.limits.linger).await
}

/// Menyerahkan koneksi HP ke panggilan yang menunggu; pipanya dijalankan tugas `dial`.
async fn accept(relay: &Relay, socket: Stream, device: DeviceId, ticket: Ticket) -> io::Result<()> {
    let waiting = {
        let mut state = relay.state.lock().unwrap();
        match state.waiting.get(&ticket) {
            Some(waiting) if waiting.device == device => state.waiting.remove(&ticket),
            _ => None,
        }
    };
    let Some(waiting) = waiting else {
        return refuse(socket, status::TIMEOUT).await;
    };
    // Gagal hanya bila pemanggil sudah pergi; soket HP lalu ikut tertutup.
    let _ = waiting.answer.send(socket);
    Ok(())
}

async fn forward(
    mut from: impl AsyncRead + Unpin,
    mut to: impl AsyncWrite + Unpin,
    active: &Mutex<Instant>,
) -> io::Result<()> {
    let mut buffer = vec![0; 16 * 1024];
    loop {
        let read = from.read(&mut buffer).await?;
        if read == 0 {
            return to.shutdown().await;
        }
        *active.lock().unwrap() = Instant::now();
        to.write_all(&buffer[..read]).await?;
        to.flush().await?;
    }
}

/// Meneruskan byte dua arah tanpa membaca isinya.
async fn splice(laptop: Stream, phone: Stream, idle: Duration, linger: Duration) -> io::Result<()> {
    let (laptop_read, laptop_write) = tokio::io::split(laptop);
    let (phone_read, phone_write) = tokio::io::split(phone);
    let active = Mutex::new(Instant::now());
    // Ujung yang putus tanpa pamit tidak pernah mengirim EOF; jangan menahan jatah aliran.
    let both = async {
        let up = forward(laptop_read, phone_write, &active);
        let down = forward(phone_read, laptop_write, &active);
        tokio::pin!(up, down);
        tokio::select! {
            result = &mut up => {
                result?;
                timeout(linger, down).await.unwrap_or(Ok(()))
            }
            result = &mut down => {
                result?;
                timeout(linger, up).await.unwrap_or(Ok(()))
            }
        }
    };
    let quiet = async {
        loop {
            let until = *active.lock().unwrap() + idle;
            if Instant::now() >= until {
                break;
            }
            sleep_until(until).await;
        }
    };
    tokio::select! {
        result = both => result,
        () = quiet => Ok(()),
    }
}
