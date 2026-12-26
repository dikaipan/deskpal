//! Aplikasi jendela (R3): sambung, dekode, tampilkan, teruskan input. Setara `App.cpp`;
//! audio, clipboard, file, resume, dan discovery menyusul di R4.

mod chrome;
mod credit;
mod dialog;
mod explain;
mod github_mark;
mod picker;
mod progress;
mod rail;
mod rate;
mod recovery;
mod share;
#[cfg(test)]
mod tests;
mod theme;
mod video;
mod window;

use std::cell::{Cell, RefCell};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use link_proto::{Message, capability, port};
use link_security::{TrustStore, data_directory};
use windows::Win32::Foundation::{CloseHandle, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BLACK_BRUSH, DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW, GetMonitorInfoW,
    GetStockObject, HBRUSH, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MONITORINFOEXW,
    MonitorFromWindow,
};
use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::CreateEventW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRect, AppendMenuW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW,
    DispatchMessageW, GWLP_USERDATA, GetSystemMenu, GetWindowLongPtrW, IDC_ARROW, LoadCursorW,
    LoadIconW, MB_ICONERROR, MB_ICONWARNING, MB_OK, MB_TOPMOST, MF_CHECKED, MF_SEPARATOR,
    MF_STRING, MSG, MessageBoxW, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
    RegisterClassExW, SW_SHOW, SetWindowLongPtrW, SetWindowsHookExW, ShowWindow, TranslateMessage,
    UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_QUIT, WNDCLASSEXW, WNDPROC, WS_OVERLAPPEDWINDOW,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::brand::PRODUCT_NAME;
use crate::discovery;
use crate::error::{Error, Result, win};
use crate::identity;
use crate::link::{ConnectOptions, DataChannel, LinkClient, PinPolicy, now_us};
use crate::probe::LatencyProbe;
use crate::relay;
use crate::security::TrustSecurity;
use crate::usb;
use crate::video::{H264Decoder, ProbeReader, Renderer, create_device};
use link_proto::relay::{Code, LAPTOP_CODE};

use share::Sharing;
use video::{VideoState, VideoWorker};
use window::{
    AUDIO_COMMAND, App, AppParts, CLIPBOARD_COMMAND, SESSION_INFO_COMMAND, info_menu_label,
    keyboard_hook,
};

/// Pola uji yang dipakai pengukur latensi bila `--launch` kosong.
const PROBE_PATTERN: &str = "com.laksa.deskpal/com.laksa.deskpal.debug.TestPatternActivity";
const CLASS: PCWSTR = w!("DeskpalClientWindow");

#[derive(Debug, Clone, Default)]
pub struct AppOptions {
    /// Audio HP dimulai menyala (menu "Audio laptop" tetap bisa mengubahnya).
    pub audio: bool,
    /// Kegagalan dikembalikan ke pemanggil tanpa kotak pesan (jendela pemilih menampilkannya).
    pub quiet: bool,
    /// Kosong = cari HP di jaringan (DNS-SD).
    pub host: String,
    /// Diisi oleh pencarian: sidik jari HP tepercaya yang dipilih.
    pub expected_fp: Option<String>,
    /// Nama HP untuk layar "Menghubungkan"; kosong = tanpa nama.
    pub phone_label: String,
    /// Diisi `sessions` bila `host` adalah kode laptop: sambungan lewat relay internet.
    pub via_relay: bool,
    /// Folder identitas dan `trusted.dat`; `None` = `%LOCALAPPDATA%\Deskpal`.
    pub data_dir: Option<PathBuf>,
    /// 0 = otomatis: refresh rate monitor.
    pub fps: u16,
    pub launch: String,
    pub force_pair: bool,
    /// Nomor seri adb HP yang disambungkan lewat kabel; `None` = jaringan (ADR-027).
    pub usb: Option<String>,
    /// `hello_flag::DESKTOP` / `MIRROR`; 0 = pilihan di HP.
    pub mode_flags: u8,
    pub control_port: Option<u16>,
    pub video_port: Option<u16>,
    pub audio_port: Option<u16>,
    /// > 0: ukur latensi sebanyak ini lalu keluar.
    pub probe_count: u32,
    /// > 0: keluar setelah sekian detik.
    pub duration_secs: u64,
    pub stats_csv: Option<PathBuf>,
    /// Hasil probe; `None` = `latency-<waktu>.csv` di folder kerja.
    pub probe_csv: Option<PathBuf>,
    pub fullscreen: bool,
    /// Hanya untuk tes: jawab "kode sama" otomatis (HP tetap yang memutuskan).
    pub auto_confirm: bool,
    /// Hanya untuk tes: nama kunci CNG pengganti identitas asli.
    pub identity_key: Option<String>,
}

impl AppOptions {
    /// Dijalankan oleh skrip (probe/uji lama): jangan menahan proses dengan kotak pesan.
    fn scripted(&self) -> bool {
        self.probe_count > 0 || self.duration_secs > 0
    }
}

fn instance() -> HINSTANCE {
    // SAFETY: modul proses sendiri selalu ada.
    unsafe { GetModuleHandleW(PCWSTR::null()) }
        .map(Into::into)
        .unwrap_or_default()
}

fn register_class(
    name: PCWSTR,
    proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
) {
    let proc: WNDPROC = Some(proc);
    // SAFETY: nama kelas konstan; pendaftaran ulang gagal tanpa akibat.
    unsafe {
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: proc,
            hInstance: instance(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            // Logo dari build.rs; binary tes tidak membawanya.
            hIcon: LoadIconW(Some(instance()), PCWSTR(std::ptr::without_provenance(1)))
                .unwrap_or_default(),
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            lpszClassName: name,
            ..Default::default()
        };
        RegisterClassExW(&class);
    }
}

fn set_app(hwnd: HWND, app: &App) {
    // SAFETY: `app` hidup sampai semua jendela yang memegang pointernya dihancurkan (lihat `run`).
    unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, std::ptr::from_ref(app) as isize) };
}

fn app_from<'a>(hwnd: HWND) -> Option<&'a App> {
    // SAFETY: nilai hanya diisi `set_app`; `App` hanya memakai Cell/RefCell sehingga referensi
    // bersama aman walau window procedure dipanggil bersarang.
    unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const App).as_ref() }
}

unsafe extern "system" fn main_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match app_from(hwnd) {
        Some(app) if !app.hwnd.get().is_invalid() => app.handle(msg, wparam, lparam),
        // SAFETY: diteruskan apa adanya.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn create_main_window() -> Result<HWND> {
    register_class(CLASS, main_proc);
    // Area klien 1180×720 sebagai awal; gambar di-letterbox ke ukuran apa pun.
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 1180,
        bottom: 720,
    };
    // SAFETY: rc valid; kelas sudah didaftarkan.
    unsafe {
        let _ = AdjustWindowRect(&mut rc, WS_OVERLAPPEDWINDOW, false);
        CreateWindowExW(
            Default::default(),
            CLASS,
            &HSTRING::from(PRODUCT_NAME),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            rc.right - rc.left,
            rc.bottom - rc.top,
            None,
            None,
            Some(instance()),
            None,
        )
    }
    .map_err(win("CreateWindowExW"))
    .inspect(|&hwnd| theme::title_bar(hwnd))
}

/// Refresh rate monitor tempat jendela berada; HP membatasinya ke kemampuannya.
fn monitor_fps(hwnd: HWND) -> u16 {
    // SAFETY: struktur keluaran valid dan ukurannya diisi.
    unsafe {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let mut mode = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
        if GetMonitorInfoW(monitor, std::ptr::from_mut(&mut info).cast::<MONITORINFO>()).as_bool()
            && EnumDisplaySettingsW(
                PCWSTR(info.szDevice.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut mode,
            )
            .as_bool()
            && mode.dmDisplayFrequency > 1
        {
            // Windows melaporkan 59 untuk monitor 59,94 Hz.
            return match mode.dmDisplayFrequency {
                59 => 60,
                hz => u16::try_from(hz).unwrap_or(60),
            };
        }
    }
    60
}

fn confirm_dialog(name: &str, code: &str) -> bool {
    // Kode dikelompokkan seperti di HP.
    let shown = if code.len() == 6 && code.is_ascii() {
        format!("{} {}", &code[..3], &code[3..])
    } else {
        code.to_owned()
    };
    dialog::show(&dialog::Content {
        step: Some(1),
        title: crate::lang::tr("Cocokkan kode", "Compare the code"),
        body: &crate::trf!("Apakah HP \"{name}\" menampilkan angka yang sama?\nSetelah itu, di HP pilih \"Sama, \
             percayai laptop ini\".", "Does the phone \"{name}\" show the same number?\nThen on the phone, choose \"Same, trust this laptop\"."
        ),
        code: Some(&shown),
        primary: crate::lang::tr("Sama, lanjutkan", "Same, continue"),
        secondary: crate::lang::tr("Tidak sama", "Different"),
    })
    .unwrap_or(false)
}

fn message_box(text: &str, error: bool) {
    let icon = if error { MB_ICONERROR } else { MB_ICONWARNING };
    // SAFETY: tanpa prasyarat.
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from(PRODUCT_NAME),
            MB_OK | MB_TOPMOST | icon,
        )
    };
}

/// Panduan baca saja di atas jendela pemiliknya.
fn guide_box(owner: HWND, text: &str) {
    // SAFETY: teks hidup sampai MessageBox kembali.
    unsafe {
        MessageBoxW(
            Some(owner),
            &HSTRING::from(text),
            &HSTRING::from(PRODUCT_NAME),
            MB_OK | windows::Win32::UI::WindowsAndMessaging::MB_ICONINFORMATION,
        )
    };
}

/// Menghancurkan jendela bila `run` berakhir lewat jalur mana pun.
struct WindowGuard(HWND);

impl Drop for WindowGuard {
    fn drop(&mut self) {
        // SAFETY: jendela dibuat thread ini; gagal bila sudah hancur (tidak apa-apa).
        unsafe {
            SetWindowLongPtrW(self.0, GWLP_USERDATA, 0);
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(self.0);
        }
    }
}

/// Menjalankan satu sesi berjendela sampai ditutup. Harus dipanggil dari thread utama.
pub fn run(options: &AppOptions) -> Result<()> {
    // SAFETY: inisialisasi proses; kegagalan DPI (mis. sudah diatur manifest) tidak fatal.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(win("CoInitializeEx"))?;
        // Timer lebih halus untuk loop UI.
        timeBeginPeriod(1);
    }
    let result = sessions(options);
    // SAFETY: pasangan timeBeginPeriod. COM dibiarkan sampai proses selesai karena objek D3D/MF
    // baru dilepas saat `session` kembali.
    unsafe { timeEndPeriod(1) };
    if let Err(e) = &result
        && !options.scripted()
        && !options.quiet
    {
        message_box(&e.to_string(), true);
    }
    result
}

/// Dibuka tanpa opsi: pilih HP, buka desktop, lalu kembali ke pemilih setelah sesi berakhir.
pub fn run_picker() -> Result<()> {
    // SAFETY: inisialisasi proses; kegagalan DPI tidak fatal.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let trust_path = data_directory()?.join("trusted.dat");
    crate::lang::load(&data_directory()?);
    let mut choice = picker::Choice::default();
    while picker::show(&mut choice, trust_path.clone())? {
        // Gagal: jelaskan, tawarkan mencoba lagi; "Kembali" membuka pemilih HP.
        let mut succeeded = true;
        while let Err(e) = run(&AppOptions {
            usb: choice.usb.clone(),
            mode_flags: choice.mode,
            host: choice.host.clone(),
            control_port: choice.port,
            expected_fp: choice.fingerprint.clone(),
            force_pair: choice.pair,
            phone_label: choice.name.clone(),
            audio: choice.audio,
            fullscreen: choice.fullscreen,
            fps: choice.fps,
            quiet: true,
            ..Default::default()
        }) {
            println!("{e}");
            let text = e.to_string();
            let explanation = choice
                .usb
                .as_ref()
                .and_then(|_| explain::usb(&text))
                .unwrap_or_else(|| explain::explain(&text));
            if !dialog::show(&dialog::Content {
                step: None,
                title: explanation.title,
                body: &explanation.body,
                code: None,
                primary: crate::lang::tr("Coba lagi", "Try again"),
                secondary: crate::lang::tr("Kembali", "Back"),
            })? {
                succeeded = false;
                break;
            }
        }
        if succeeded {
            rate::after_session(&data_directory()?);
        }
    }
    Ok(())
}

/// Pilihan yang tetap berlaku saat sesi disambung ulang.
#[derive(Debug, Clone, Copy)]
struct Prefs {
    fullscreen: bool,
    audio: bool,
}

/// Sesi HP yang bisa dipulihkan.
#[derive(Debug, Clone)]
struct Resume {
    session_id: u32,
    fingerprint: String,
}

enum Outcome {
    /// Ditutup pengguna, durasi habis, atau probe selesai.
    Closed,
    /// Jaringan putus dan HP menahan sesi.
    Lost(Resume),
}

/// Menjalankan sesi, lalu menyambung ulang selama HP masih menahannya (PROTOCOL.md "Resume").
fn sessions(options: &AppOptions) -> Result<()> {
    // Alamat ditentukan sekali; sambung ulang memakai alamat yang sama.
    let mut options = options.clone();
    if options.host.is_empty() {
        find_phone(&mut options)?;
    }
    let bridge = relay_bridge(&mut options)?;
    let cable = usb_forward(&mut options)?;
    let options = &options;
    let mut prefs = Prefs {
        fullscreen: options.fullscreen,
        audio: options.audio,
    };
    let mut resume: Option<Resume> = None;
    let mut recovery: Option<recovery::RecoveryWindow> = None;
    loop {
        // Penolakan relay lebih jelas daripada "koneksi ditutup" yang dilihat sesi.
        let outcome =
            session(options, resume.as_ref(), &mut prefs, recovery.as_ref()).map_err(|e| {
                match bridge.as_ref().and_then(relay::Bridge::take_error) {
                    Some(why) => Error::Refused(why),
                    None => e,
                }
            });
        match outcome {
            Ok(Outcome::Closed) => return Ok(()),
            Ok(Outcome::Lost(lost)) => {
                println!("koneksi terputus, mencoba memulihkan sesi ...");
                resume = Some(lost);
                // Tenggat dihitung dari putus terakhir.
                recovery = Some(recovery::RecoveryWindow::open()?);
            }
            Err(e @ Error::SessionGone) => return Err(e),
            Err(e) if recovery.is_some() => println!("belum tersambung: {e}"),
            Err(e) => return Err(e),
        }
        if let Some(window) = &recovery {
            match window.wait_before_retry() {
                // Terusan hilang saat kabel dicabut; pasang lagi di port yang sama.
                recovery::Wait::Retry => {
                    if let Some(cable) = &cable
                        && let Err(e) = cable.refresh()
                    {
                        println!("{e}");
                    }
                }
                recovery::Wait::Cancelled => return Ok(()),
                recovery::Wait::Expired => {
                    return Err(Error::Refused(
                        crate::lang::tr(
                            "Koneksi terputus dan sesi tidak bisa dipulihkan.",
                            "The connection was lost and the session could not be restored.",
                        )
                        .into(),
                    ));
                }
            }
        }
    }
}

/// Kode laptop di `host` diganti jembatan loopback ke relay.
fn relay_bridge(options: &mut AppOptions) -> Result<Option<relay::Bridge>> {
    let Some(code) = Code::parse(LAPTOP_CODE, &options.host) else {
        return Ok(None);
    };
    let dir = match &options.data_dir {
        Some(d) => d.clone(),
        None => data_directory()?,
    };
    let cert = match &options.identity_key {
        Some(key) => identity::load_or_create_named(&dir, "CN=Deskpal Link client", key)?,
        None => identity::load_or_create(&dir)?,
    };
    let bridge = relay::Bridge::start(code, Arc::new(cert))?;
    options.host = "127.0.0.1".into();
    options.control_port = Some(bridge.control_port);
    options.video_port = Some(bridge.video_port);
    options.audio_port = Some(bridge.audio_port);
    options.expected_fp = None;
    options.force_pair = false;
    options.via_relay = true;
    Ok(Some(bridge))
}

/// Mode USB: tiga port diteruskan lewat kabel, lalu HP dihubungi di loopback.
fn usb_forward(options: &mut AppOptions) -> Result<Option<usb::Forward>> {
    let Some(serial) = options.usb.clone() else {
        return Ok(None);
    };
    let forward = usb::Forward::open(&serial)?;
    // Desktop memerlukan proses di HP; lewat kabel bisa dinyalakan dari sini, tanpa Wi-Fi.
    if options.mode_flags & link_proto::hello_flag::DESKTOP != 0
        && let Err(e) = forward.activate_desktop()
    {
        println!("{e}");
    }
    let [control, video, audio] = forward.ports;
    options.host = "127.0.0.1".into();
    options.control_port = Some(control);
    options.video_port = Some(video);
    options.audio_port = Some(audio);
    Ok(Some(forward))
}

fn find_phone(options: &mut AppOptions) -> Result<()> {
    let dir = match &options.data_dir {
        Some(d) => d.clone(),
        None => data_directory()?,
    };
    let trust = TrustStore::load_from(&dir.join("trusted.dat"))?;
    println!("mencari HP di jaringan ...");
    let phones = discovery::discover(Duration::from_millis(2500)).unwrap_or_else(|e| {
        println!("{e}");
        Vec::new()
    });
    for p in &phones {
        let known = if trust.find_by_prefix(&p.fp_prefix).is_some() {
            " (tepercaya)"
        } else {
            ""
        };
        println!("  '{}' di {}:{}{known}", p.name, p.host, p.port);
    }
    let Some(target) = discovery::choose(&phones, &trust) else {
        return Err(Error::Refused(
            crate::lang::tr("HP tidak ditemukan.\n\nPastikan HP dan laptop di Wi-Fi yang sama dan aplikasi Deskpal \
             di HP aktif.\n\nBisa juga sambung manual: deskpal-client-rs --host <alamat IP HP> \
             (alamat ada di aplikasi Deskpal, kartu Deskpal Link).", "Phone not found.\n\nMake sure phone and laptop are on the same Wi-Fi and Deskpal is open on the phone, or enter its address (shown in Deskpal on the phone, Deskpal Link card).")
                .into(),
        ));
    };
    if phones.is_empty() {
        println!(
            "tidak ada HP yang menjawab; mencoba alamat terakhir '{}' {}",
            target.name, target.host
        );
    }
    options.host = target.host;
    options.control_port = options.control_port.or(target.port);
    options.expected_fp = target.expected_fp;
    Ok(())
}

fn session(
    options: &AppOptions,
    resume: Option<&Resume>,
    prefs: &mut Prefs,
    recovery: Option<&recovery::RecoveryWindow>,
) -> Result<Outcome> {
    // Hanya dari jendela pemilih; skrip dan sambung ulang punya tampilannya sendiri.
    let target = if options.phone_label.is_empty() {
        "HP".to_owned()
    } else {
        options.phone_label.clone()
    };
    let waiting = Rc::new(RefCell::new(
        (options.quiet && resume.is_none())
            .then(|| progress::Progress::open(progress::Status::connecting(&target)))
            .flatten(),
    ));
    let hwnd = create_main_window()?;
    let _window = WindowGuard(hwnd);
    let (device, context) = create_device()?;
    let renderer = Renderer::new(hwnd, &device, &context)?;
    let decoder = H264Decoder::new(&device)?;

    let dir = match &options.data_dir {
        Some(d) => d.clone(),
        None => data_directory()?,
    };
    let cert = Arc::new(match &options.identity_key {
        Some(key) => identity::load_or_create_named(&dir, "CN=Deskpal Link client", key)?,
        None => identity::load_or_create(&dir)?,
    });
    println!(
        "laptop ini: {}",
        &link_security::to_hex(&cert.fingerprint()?)[..16]
    );
    let trust_path = dir.join("trusted.dat");
    let trust = TrustStore::load_from(&trust_path)?;
    let expected_fp = options.expected_fp.clone().or_else(|| {
        // Alamat loopback relay tidak mengenali HP mana pun.
        trust
            .find_by_host(&options.host)
            .filter(|_| !options.via_relay)
            .map(|p| p.fingerprint_hex.clone())
    });
    let auto = options.auto_confirm;
    let pairing = Rc::clone(&waiting);
    let quiet = options.quiet;
    let mut security = TrustSecurity {
        trust,
        trust_path: Some(trust_path.clone()),
        policy: PinPolicy {
            expected_fp,
            force_pair: options.force_pair && resume.is_none(),
            resume_fp: resume.map(|r| r.fingerprint.clone()),
            known_only: options.via_relay,
            ..Default::default()
        },
        // Loopback USB bukan alamat HP: jangan disimpan.
        host: if options.usb.is_some() {
            String::new()
        } else {
            options.host.clone()
        },
        confirm: Box::new(move |name, code| {
            println!("Pairing dengan HP \"{name}\". Kode: {code}");
            // Layar tunggu disingkirkan selama kode dicocokkan, lalu meminta persetujuan HP.
            pairing.borrow_mut().take();
            let same = auto || confirm_dialog(name, code);
            if same && quiet {
                *pairing.borrow_mut() = progress::Progress::open(progress::Status::approve());
            }
            same
        }),
        phone_name: String::new(),
    };

    let computer = std::env::var("COMPUTERNAME").unwrap_or_else(|_| PRODUCT_NAME.to_owned());
    let mut connect = ConnectOptions::new(&options.host, computer);
    connect.fps = if options.fps == 0 {
        monitor_fps(hwnd)
    } else {
        options.fps
    };
    connect.launch = if options.probe_count > 0 && options.launch.is_empty() {
        PROBE_PATTERN.to_owned()
    } else {
        options.launch.clone()
    };
    // Probe berakhir sendiri; sesi yang ditahan hanya akan memblokir sambungan berikutnya.
    connect.resumable = options.probe_count == 0;
    connect.mode_flags = options.mode_flags;
    if let Some(r) = resume {
        connect.resume_session_id = r.session_id;
        connect.launch.clear();
    }
    if let Some(p) = options.control_port {
        connect.control_port = p;
    }
    if let Some(p) = options.video_port {
        connect.video_port = p;
    }
    println!(
        "menyambung ke {} ({} fps diminta) ...",
        options.host, connect.fps
    );
    if options.via_relay {
        connect.connect_timeout = Duration::from_secs(20);
    }
    let (mut client, events) = LinkClient::connect(&connect, &cert, &mut security)?;
    waiting.borrow_mut().take();
    let welcome = client.welcome().clone();
    println!(
        "tersambung: sesi {}, {}x{} @ {} dpi, {} fps",
        welcome.session_id,
        welcome.width,
        welcome.height,
        welcome.dpi,
        welcome.fps.unwrap_or(0)
    );
    // Ingat alamat HP ini untuk lain kali.
    if !options.via_relay
        && options.usb.is_none()
        && security
            .trust
            .remember_connection(client.host_fingerprint(), &options.host)
            .is_some()
        && let Err(e) = security.trust.save_to(&trust_path)
    {
        println!("daftar HP tepercaya tidak bisa disimpan: {e}");
    }

    // Kode HP dari undangan hanya dikirim lewat jaringan lokal ke HP tepercaya (ADR-025).
    if !options.via_relay
        && client.has_capability(capability::RELAY_SETUP)
        && security.trust.find(client.host_fingerprint()).is_some()
        && let Some(code) = crate::invite::pending(&dir)
    {
        client.send(&Message::RelayOffer(code))?;
        println!("undangan internet dikirim; setujui di HP");
    }

    let stats_file = match &options.stats_csv {
        Some(path) => {
            // Sesudah resume, baris berikutnya ditambahkan ke berkas yang sama.
            let mut file = OpenOptions::new()
                .create(true)
                .append(resume.is_some())
                .write(true)
                .truncate(resume.is_none())
                .open(path)?;
            if resume.is_none() {
                writeln!(
                    file,
                    "t_s,recv_fps,decoded_fps,presented_fps,mbps,rtt_ms,decode_ms,\
                     frame_age_avg_ms,frame_age_max_ms,host_encoded_fps,host_dropped"
                )?;
            }
            Some(file)
        }
        None => None,
    };

    // SAFETY: event auto-reset tanpa nama; ditutup setelah thread video selesai.
    let wake = unsafe { CreateEventW(None, false, false, None) }.map_err(win("CreateEventW"))?;
    let state = Arc::new(VideoState::new(wake));
    let probe = (options.probe_count > 0).then(|| {
        Arc::new(LatencyProbe::new(
            options.probe_count,
            Duration::from_secs(3),
        ))
    });
    let probe_reader = match &probe {
        Some(p) => Some((Arc::clone(p), ProbeReader::new(&device, &context)?)),
        None => None,
    };
    let phone_name = if security.phone_name.is_empty() {
        options.host.clone()
    } else {
        security.phone_name.clone()
    };
    // Audio memakai portnya sendiri; file memakai port video (PROTOCOL.md).
    let channel = |port| DataChannel {
        host: connect.host.clone(),
        port,
        cert: Arc::clone(&cert),
        host_fp_hex: client.host_fingerprint().to_owned(),
        session_id: welcome.session_id,
    };
    let sharing = Sharing::new(
        hwnd,
        welcome.capabilities.unwrap_or(0),
        client.sender(),
        channel(options.audio_port.unwrap_or(port::AUDIO)),
        channel(connect.video_port),
        prefs.audio,
    );
    let app = App::new(AppParts {
        hwnd,
        sender: client.sender(),
        renderer,
        video: Arc::clone(&state),
        probe: probe.clone(),
        phone_name,
        video_size: (u32::from(welcome.width), u32::from(welcome.height)),
        sharing,
        stats_file,
    });

    let worker = VideoWorker {
        state: Arc::clone(&state),
        events,
        data_dir: dir.clone(),
        decoder,
        sender: client.sender(),
        probe: probe_reader,
    };
    let video_thread = std::thread::Builder::new()
        .name("deskpal-decode".into())
        .spawn(move || worker.run())?;
    let probe_stop = Arc::new(AtomicBool::new(false));
    let probe_thread = match &probe {
        Some(probe) => {
            let (probe, stop) = (Arc::clone(probe), Arc::clone(&probe_stop));
            let sender = client.sender();
            Some(
                std::thread::Builder::new()
                    .name("deskpal-probe".into())
                    .spawn(move || probe.run(|m| sender.send(&m), || sender.rtt_us(), &stop))?,
            )
        }
        None => None,
    };

    let reason: Cell<Option<&str>> = Cell::new(None);
    // SAFETY: jendela dan hook milik thread ini; `app` hidup lebih lama daripada keduanya
    // (jendela dilepas dari `app` sebelum fungsi ini kembali).
    unsafe {
        set_app(hwnd, &app);
        match chrome::create_navigation_bar(hwnd) {
            Ok(nav) => {
                set_app(nav, &app);
                app.nav.set(nav);
            }
            Err(e) => println!("bilah navigasi tidak bisa dibuat: {e}"),
        }
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), Some(instance()), 0);
        if hook.is_err() {
            println!("hook keyboard gagal: Win/Alt+Tab tetap ke Windows");
        }
        let menu = GetSystemMenu(hwnd, false);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        {
            let sharing = app.sharing.borrow();
            if sharing.has_clipboard() {
                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    CLIPBOARD_COMMAND,
                    &HSTRING::from(crate::lang::tr("Clipboard dua arah", "Two-way clipboard")),
                );
            }
            if sharing.has_audio() {
                let checked = if sharing.audio_on() {
                    MF_CHECKED
                } else {
                    MF_STRING
                };
                let _ = AppendMenuW(
                    menu,
                    MF_STRING | checked,
                    AUDIO_COMMAND,
                    &HSTRING::from(crate::lang::tr("Audio laptop", "Laptop audio")),
                );
            }
        }
        let _ = AppendMenuW(menu, MF_STRING, SESSION_INFO_COMMAND, info_menu_label());
        app.update_title();
        let _ = ShowWindow(hwnd, SW_SHOW);
        if let Some(window) = recovery {
            window.hide();
        }
        if prefs.fullscreen {
            app.toggle_fullscreen();
        }
        app.start_us.set(now_us());

        let handles = [wake];
        let mut msg = MSG::default();
        'ui: loop {
            // Bangun karena frame baru atau pesan jendela; batas 100 ms menjaga statistik.
            MsgWaitForMultipleObjects(Some(&handles), false, 100, QS_ALLINPUT);
            app.render(false);
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'ui;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            app.tick();
            if state.ended().is_some() {
                break;
            }
            if options.duration_secs > 0
                && now_us() - app.start_us.get() >= options.duration_secs as i64 * 1_000_000
            {
                reason.set(Some("durasi tercapai"));
                break;
            }
            if probe.as_ref().is_some_and(|p| p.finished()) {
                reason.set(Some("probe selesai"));
                break;
            }
        }
        if let Ok(hook) = hook {
            let _ = UnhookWindowsHookEx(hook);
        }
        prefs.fullscreen = app.is_fullscreen();
        prefs.audio = app.sharing.borrow().audio_on();
        // Sembunyikan dulu agar tidak ada input lagi sementara sesi ditutup.
        app.close();
    }
    // WM_QUIT dari jendela ini tidak boleh langsung menutup sesi berikutnya.
    drain_quit();

    let ended = state.ended();
    state.stop.store(true, Ordering::SeqCst);
    probe_stop.store(true, Ordering::SeqCst);
    if let Some(probe) = &probe {
        probe.wake();
    }
    if let Some(t) = probe_thread {
        let _ = t.join();
    }
    let _ = video_thread.join();
    // Audio dan file ditutup sebelum sesi diakhiri.
    app.sharing.borrow_mut().stop();
    if ended.is_none() {
        client.goodbye();
    }
    client.stop();
    // SAFETY: tidak ada lagi thread yang memakai event.
    let _ = unsafe { CloseHandle(wake) };

    let seconds = (now_us() - app.start_us.get()) as f64 / 1e6;
    let frames = app.total_frames.get();
    println!(
        "sesi berakhir ({}): {frames} frame dalam {seconds:.1} s ({:.1} fps rata-rata)",
        ended
            .as_ref()
            .map(|e| e.reason.as_str())
            .or(reason.get())
            .unwrap_or("jendela ditutup"),
        frames as f64 / seconds.max(0.001),
    );
    if let Some(probe) = &probe {
        let (csv, summary) = probe.report();
        let path = options
            .probe_csv
            .clone()
            .unwrap_or_else(|| format!("latency-{}.csv", timestamp()).into());
        std::fs::write(&path, csv)?;
        println!("{summary} | CSV {}", path.display());
    }
    match ended {
        Some(end) if end.network => {
            let trusted = security.trust.find(client.host_fingerprint()).is_some();
            if connect.resumable && trusted && client.has_capability(capability::RESUME) {
                Ok(Outcome::Lost(Resume {
                    session_id: welcome.session_id,
                    fingerprint: client.host_fingerprint().to_owned(),
                }))
            } else {
                Err(Error::Refused(crate::trf!(
                    "Koneksi terputus: {}",
                    "Disconnected: {}",
                    end.reason
                )))
            }
        }
        Some(end) => Err(Error::Refused(end.reason)),
        None => Ok(Outcome::Closed),
    }
}

fn drain_quit() {
    let mut msg = MSG::default();
    // SAFETY: hanya membuang WM_QUIT dari antrean thread ini.
    while unsafe { PeekMessageW(&mut msg, None, WM_QUIT, WM_QUIT, PM_REMOVE) }.as_bool() {}
}

fn timestamp() -> String {
    // SAFETY: tanpa prasyarat.
    let t = unsafe { GetLocalTime() };
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}
