//! `deskpal-client-rs`: desktop HP di jendela laptop. Dengan `--out`, sesi tanpa tampilan yang
//! menyimpan video ke berkas H.264 (R2).

// Versi rilis tidak membuka jendela terminal; keluaran tetap tampil bila dijalankan dari terminal.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs::File;
use std::io::{BufWriter, Write};
use std::process::ExitCode;
use std::time::Duration;

use client_win::app::{self, AppOptions};
use client_win::brand::PRODUCT_NAME;
use client_win::discovery;
use client_win::identity;
use client_win::link::{ConnectOptions, PinPolicy};
use client_win::security::TrustSecurity;
use client_win::session::record;
use client_win::setup;
use link_security::{TrustStore, data_directory};
use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

const USAGE: &str = "\
pemakaian: deskpal-client-rs [opsi]

Tanpa opsi: jendela pemilih HP.

  --host <alamat>        alamat HP; tanpa ini HP dicari di jaringan (USB: 127.0.0.1 setelah
                         adb forward)
  --list                 tampilkan HP tepercaya dan HP di jaringan
  --forget <awalan>      lupakan HP tepercaya (awalan sidik jari, minimal 8 hex)
  --pair                 pairing ulang (HP lain / HP di-reset)
  --fps <n>              FPS yang diminta (default: refresh rate monitor)
  --launch <komponen>    aplikasi Android yang dibuka
  --fullscreen           mulai layar penuh (Ctrl kanan + F untuk beralih)
  --probe <n>            ukur latensi klik->frame n kali, tulis latency-*.csv, lalu keluar
  --duration <detik>     keluar setelah sekian detik
  --stats-csv <berkas>   tulis statistik tiap detik
  --out <berkas>         TANPA jendela: simpan aliran H.264 (Annex-B), default 10 detik
  --control-port <n>     default 47800
  --video-port <n>       default 47801 (juga dipakai kirim file)
  --audio-port <n>       default 47802
  --data-dir <folder>    folder identitas + trusted.dat (default %LOCALAPPDATA%\\Deskpal)
  --test-confirm-code    jawab 'sama' otomatis (hanya untuk tes)
  --help";

struct Args {
    host: String,
    out: String,
    probe: u32,
    stats_csv: Option<String>,
    fullscreen: bool,
    duration: u64,
    fps: u16,
    launch: String,
    pair: bool,
    control_port: Option<u16>,
    video_port: Option<u16>,
    audio_port: Option<u16>,
    list: bool,
    forget: Option<String>,
    data_dir: Option<String>,
    auto_confirm: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let mut a = Args {
        host: String::new(),
        out: String::new(),
        probe: 0,
        stats_csv: None,
        fullscreen: false,
        duration: 0,
        fps: 0,
        launch: String::new(),
        pair: false,
        control_port: None,
        video_port: None,
        audio_port: None,
        list: false,
        forget: None,
        data_dir: None,
        auto_confirm: false,
    };
    fn value(it: &mut impl Iterator<Item = String>, name: &str) -> Result<String, String> {
        it.next().ok_or_else(|| format!("{name} butuh nilai"))
    }
    fn number<T: std::str::FromStr>(s: &str, name: &str) -> Result<T, String> {
        s.parse()
            .map_err(|_| format!("{name}: '{s}' bukan angka yang valid"))
    }
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--host" => a.host = value(&mut it, &arg)?,
            "--out" => a.out = value(&mut it, &arg)?,
            "--probe" => a.probe = number(&value(&mut it, &arg)?, &arg)?,
            "--stats-csv" => a.stats_csv = Some(value(&mut it, &arg)?),
            "--fullscreen" => a.fullscreen = true,
            "--duration" => a.duration = number(&value(&mut it, &arg)?, &arg)?,
            "--fps" => a.fps = number(&value(&mut it, &arg)?, &arg)?,
            "--launch" => a.launch = value(&mut it, &arg)?,
            "--pair" => a.pair = true,
            "--control-port" => a.control_port = Some(number(&value(&mut it, &arg)?, &arg)?),
            "--video-port" => a.video_port = Some(number(&value(&mut it, &arg)?, &arg)?),
            "--audio-port" => a.audio_port = Some(number(&value(&mut it, &arg)?, &arg)?),
            "--list" => a.list = true,
            "--forget" => a.forget = Some(value(&mut it, &arg)?),
            "--data-dir" => a.data_dir = Some(value(&mut it, &arg)?),
            "--test-confirm-code" => a.auto_confirm = true,
            "--help" | "-h" => return Err(USAGE.to_owned()),
            other => return Err(format!("opsi tidak dikenal: {other}\n\n{USAGE}")),
        }
    }
    if a.host.is_empty() && !a.out.is_empty() {
        return Err(format!("--out butuh --host\n\n{USAGE}"));
    }
    Ok(a)
}

fn run_window(a: &Args) -> Result<(), String> {
    app::run(&AppOptions {
        host: a.host.clone(),
        data_dir: a.data_dir.as_ref().map(Into::into),
        fps: a.fps,
        launch: a.launch.clone(),
        force_pair: a.pair,
        control_port: a.control_port,
        video_port: a.video_port,
        audio_port: a.audio_port,
        probe_count: a.probe,
        audio: true,
        duration_secs: a.duration,
        stats_csv: a.stats_csv.as_ref().map(Into::into),
        fullscreen: a.fullscreen,
        auto_confirm: a.auto_confirm,
        ..Default::default()
    })
    .map_err(|e| e.to_string())
}

fn trust_file(a: &Args) -> Result<std::path::PathBuf, String> {
    let dir = match &a.data_dir {
        Some(d) => d.into(),
        None => data_directory().map_err(|e| e.to_string())?,
    };
    Ok(dir.join("trusted.dat"))
}

fn list_phones(a: &Args) -> Result<(), String> {
    let trust = TrustStore::load_from(&trust_file(a)?).map_err(|e| e.to_string())?;
    println!("HP tepercaya:");
    for p in trust.phones() {
        let short = p.fingerprint_hex.get(..16).unwrap_or(&p.fingerprint_hex);
        println!("  {short}  {:<30} terakhir di {}", p.name, p.last_host);
    }
    println!("mencari di jaringan ...");
    let found = discovery::discover(Duration::from_secs(3)).map_err(|e| e.to_string())?;
    for p in &found {
        println!("  {}  {}:{}  {}", p.fp_prefix, p.host, p.port, p.name);
    }
    if found.is_empty() {
        println!("  (tidak ada HP yang menjawab)");
    }
    Ok(())
}

fn forget_phone(a: &Args, prefix: &str) -> Result<(), String> {
    let prefix: String = prefix
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_lowercase();
    if prefix.len() < 8 {
        return Err("--forget butuh minimal 8 hex awal sidik jari".into());
    }
    let path = trust_file(a)?;
    let mut trust = TrustStore::load_from(&path).map_err(|e| e.to_string())?;
    if !trust.remove(&prefix) {
        return Err("tidak ada HP tepercaya dengan sidik jari itu".into());
    }
    trust.save_to(&path).map_err(|e| e.to_string())?;
    println!("HP dilupakan.");
    Ok(())
}

fn record_headless(a: &Args) -> Result<(), String> {
    let dir = match &a.data_dir {
        Some(d) => d.into(),
        None => data_directory().map_err(|e| e.to_string())?,
    };
    let cert = identity::load_or_create(&dir).map_err(|e| e.to_string())?;
    let trust_path = dir.join("trusted.dat");
    let trust = TrustStore::load_from(&trust_path).map_err(|e| e.to_string())?;
    let expected_fp = trust
        .find_by_host(&a.host)
        .map(|p| p.fingerprint_hex.clone());

    let auto = a.auto_confirm;
    let mut security = TrustSecurity {
        trust,
        trust_path: Some(trust_path),
        policy: PinPolicy {
            expected_fp,
            force_pair: a.pair,
            ..Default::default()
        },
        host: a.host.clone(),
        confirm: Box::new(move |name, code| {
            println!("Pairing dengan HP \"{name}\". Kode: {code}");
            if auto {
                return true;
            }
            print!("Apakah HP menampilkan kode yang sama? [y/N] ");
            let _ = std::io::stdout().flush();
            let mut line = String::new();
            std::io::stdin().read_line(&mut line).is_ok()
                && matches!(line.trim().to_lowercase().as_str(), "y" | "ya")
        }),
        phone_name: String::new(),
    };

    let mut options = ConnectOptions::new(&a.host, hostname());
    options.fps = if a.fps == 0 { 60 } else { a.fps };
    options.launch.clone_from(&a.launch);
    if let Some(p) = a.control_port {
        options.control_port = p;
    }
    if let Some(p) = a.video_port {
        options.video_port = p;
    }

    let file = File::create(&a.out).map_err(|e| format!("tidak bisa membuat {}: {e}", a.out))?;
    let mut out = BufWriter::new(file);
    let summary = record(
        &options,
        &cert,
        &mut security,
        &mut out,
        Duration::from_secs(if a.duration == 0 { 10 } else { a.duration }),
        |m| println!("{m}"),
    )
    .map_err(|e| e.to_string())?;
    println!(
        "selesai: {} frame ({} keyframe), {} paket config, {} byte -> {}; RTT {:.1} ms{}",
        summary.frames,
        summary.keyframes,
        summary.config_packets,
        summary.bytes,
        a.out,
        summary.rtt_us as f64 / 1000.0,
        summary
            .disconnected
            .map(|r| format!("; putus: {r}"))
            .unwrap_or_default(),
    );
    Ok(())
}

fn hostname() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| PRODUCT_NAME.to_owned())
}

fn report(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("{PRODUCT_NAME}: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    // SAFETY: tanpa prasyarat; gagal bila tidak dijalankan dari terminal (tidak apa-apa).
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    if let Ok(exe) = std::env::current_exe() {
        // Hanya untuk uji paket: tulis isi pemasangan tanpa registry atau pintasan.
        if let [option, dir] = arguments.as_slice()
            && option == "--extract-only"
        {
            return report(setup::extract(&exe, dir.as_ref()).map_err(|e| e.to_string()));
        }
        if let Ok(dir) = data_directory() {
            client_win::lang::load(&dir);
        }
        if arguments.is_empty() && setup::is_setup(&exe) {
            return report(setup::run(&exe).map_err(|e| e.to_string()));
        }
    }
    if arguments.is_empty() {
        return report(app::run_picker().map_err(|e| e.to_string()));
    }
    let args = match parse_args() {
        Ok(a) => a,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::from(2);
        }
    };
    let result = if args.list {
        list_phones(&args)
    } else if let Some(prefix) = &args.forget {
        forget_phone(&args, prefix)
    } else if args.out.is_empty() {
        run_window(&args)
    } else {
        record_headless(&args)
    };
    report(result)
}
