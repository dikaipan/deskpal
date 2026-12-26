//! Mode USB (ADR-027): menemukan HP lewat `adb` dan meneruskan tiga port Deskpal Link lewat kabel.
//! `adb` tidak dibawa Deskpal; dipakai yang sudah terpasang di komputer. Sambungannya tetap TLS
//! dengan sertifikat HP yang sama seperti lewat Wi-Fi.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use link_proto::port;

use crate::error::{Error, Result};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const TIMEOUT: Duration = Duration::from_secs(10);

/// HP yang terlihat lewat kabel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub serial: String,
    /// Nama model dari adb; kosong bila belum diizinkan.
    pub model: String,
    /// `false` = dialog "Izinkan USB debugging" di HP belum disetujui.
    pub authorized: bool,
}

/// Hasil satu pencarian lewat kabel.
#[derive(Debug, Clone, Default)]
pub struct Scan {
    /// `false` = `adb` tidak ditemukan di komputer ini.
    pub adb: bool,
    pub devices: Vec<Device>,
}

/// `adb.exe` di samping aplikasi, di PATH, atau di tempat pemasangan yang lazim.
pub fn find_adb() -> Option<PathBuf> {
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut folders: Vec<PathBuf> = Vec::new();
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(PathBuf::from))
    {
        folders.push(dir.join("platform-tools"));
        folders.push(dir);
    }
    if let Some(path) = std::env::var_os("PATH") {
        folders.extend(std::env::split_paths(&path).filter(|p| p.is_absolute()));
    }
    for sdk in [env("ANDROID_HOME"), env("ANDROID_SDK_ROOT")]
        .into_iter()
        .flatten()
    {
        folders.push(sdk.join("platform-tools"));
    }
    if let Some(local) = env("LOCALAPPDATA") {
        folders.push(local.join("Android\\Sdk\\platform-tools"));
        folders.push(local.join("Microsoft\\WinGet\\Links"));
        // winget memasang di folder yang namanya memuat sumber paket.
        if let Ok(entries) = std::fs::read_dir(local.join("Microsoft\\WinGet\\Packages")) {
            folders.extend(
                entries
                    .flatten()
                    .filter(|e| {
                        e.file_name()
                            .to_string_lossy()
                            .starts_with("Google.PlatformTools")
                    })
                    .map(|e| e.path().join("platform-tools")),
            );
        }
    }
    folders
        .into_iter()
        .map(|f| f.join("adb.exe"))
        .find(|p| p.is_file())
}

/// Menjalankan adb tanpa jendela, dengan batas waktu. `capture` = ambil keluaran standar.
fn adb_run(adb: &PathBuf, args: &[&str], capture: bool) -> Result<String> {
    let failed = |what: &str| Error::Refused(format!("USB: {what}"));
    let out = || {
        if capture {
            Stdio::piped()
        } else {
            Stdio::null()
        }
    };
    let mut child = Command::new(adb)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(out())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| failed(&e.to_string()))?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(failed("adb tidak menjawab / adb is not responding"));
        }
        std::thread::sleep(Duration::from_millis(30));
    };
    if !status.success() {
        return Err(failed(crate::lang::tr(
            "adb gagal. Cabut lalu pasang lagi kabelnya.",
            "adb failed. Unplug the cable and plug it in again.",
        )));
    }
    let mut text = String::new();
    if let Some(mut pipe) = child.stdout.take() {
        pipe.read_to_string(&mut text)?;
    }
    Ok(text)
}

/// Keluaran `adb devices -l`. Emulator dan adb nirkabel dilewati: ini mode kabel.
fn parse_devices(text: &str) -> Vec<Device> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let serial = words.next()?;
            let state = words.next()?;
            if serial.starts_with("emulator-") || serial.contains(':') || serial.contains("._adb") {
                return None;
            }
            let authorized = match state {
                "device" => true,
                "unauthorized" => false,
                _ => return None,
            };
            let model = words
                .find_map(|w| w.strip_prefix("model:"))
                .unwrap_or_default()
                .replace('_', " ");
            Some(Device {
                serial: serial.to_owned(),
                model,
                authorized,
            })
        })
        .collect()
}

pub fn scan() -> Scan {
    let Some(adb) = find_adb() else {
        return Scan::default();
    };
    // Daemon dijalankan lebih dulu tanpa pipa, agar tidak mewarisi pipa keluaran `devices`.
    let devices = adb_run(&adb, &["start-server"], false)
        .and_then(|_| adb_run(&adb, &["devices", "-l"], true))
        .map(|text| parse_devices(&text))
        .unwrap_or_else(|e| {
            println!("{e}");
            Vec::new()
        });
    Scan { adb: true, devices }
}

/// Terusan port selama sesi; dilepas saat di-drop.
pub struct Forward {
    adb: PathBuf,
    serial: String,
    /// Port lokal untuk control, video, audio.
    pub ports: [u16; 3],
}

/// Paket aplikasi di HP dan kelas proses desktopnya (`PrivilegedMain`, ADR-004).
const PACKAGE: &str = "com.laksa.deskpal";
const HELPER_CLASS: &str = "com.laksa.deskpal.privileged.PrivilegedMain";

/// Lokasi APK dari `pm path`; ditolak bila bentuknya tidak seperti jalur APK terpasang, karena
/// nilainya masuk ke perintah shell.
fn apk_path(text: &str) -> Option<&str> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("package:"))
        .find(|p| p.ends_with("/base.apk"))
        .filter(|p| {
            p.starts_with("/data/app/")
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "/_.=~-".contains(c))
        })
}

fn version_code(text: &str) -> Option<u32> {
    text.split_whitespace()
        .find_map(|w| w.strip_prefix("versionCode="))
        .and_then(|v| v.parse().ok())
}

const REMOTE: [u16; 3] = [port::CONTROL, port::VIDEO, port::AUDIO];

impl Forward {
    pub fn open(serial: &str) -> Result<Self> {
        let adb = find_adb().ok_or_else(|| {
            Error::Refused(
                crate::lang::tr("USB: adb tidak ditemukan.", "USB: adb was not found.").into(),
            )
        })?;
        adb_run(&adb, &["start-server"], false)?;
        let mut forward = Self {
            adb,
            serial: serial.to_owned(),
            ports: [0; 3],
        };
        for (index, remote) in REMOTE.into_iter().enumerate() {
            // tcp:0 = adb memilih port lokal yang bebas dan mencetak nomornya.
            let remote = format!("tcp:{remote}");
            let text = adb_run(
                &forward.adb,
                &["-s", serial, "forward", "tcp:0", &remote],
                true,
            )?;
            forward.ports[index] = text
                .trim()
                .parse()
                .map_err(|_| Error::Refused("USB: adb forward".into()))?;
        }
        Ok(forward)
    }

    /// Menyalakan proses desktop di HP lewat kabel, seperti yang dilakukan HP sendiri lewat
    /// Debugging nirkabel. Aman diulang: proses versi sama hanya menyerahkan dirinya lagi.
    pub fn activate_desktop(&self) -> Result<()> {
        let shell =
            |command: &str| adb_run(&self.adb, &["-s", &self.serial, "shell", command], true);
        let paths = shell(&format!("pm path {PACKAGE}"))?;
        let info = shell(&format!("dumpsys package {PACKAGE}"))?;
        let (Some(apk), Some(version)) = (apk_path(&paths), version_code(&info)) else {
            return Err(Error::Refused(
                crate::lang::tr(
                    "USB: Deskpal belum terpasang di HP ini.",
                    "USB: Deskpal is not installed on this phone.",
                )
                .into(),
            ));
        };
        shell(&format!(
            "CLASSPATH={apk} setsid nohup app_process /system/bin --nice-name=deskpal_privileged \
             {HELPER_CLASS} {PACKAGE}.binder {version} >/dev/null 2>&1 & sleep 3"
        ))?;
        Ok(())
    }

    /// Memasang ulang terusan di port lokal yang sama, sesudah kabel dicabut lalu dipasang lagi.
    pub fn refresh(&self) -> Result<()> {
        for (local, remote) in self.ports.into_iter().zip(REMOTE) {
            let local = format!("tcp:{local}");
            let remote = format!("tcp:{remote}");
            adb_run(
                &self.adb,
                &["-s", &self.serial, "forward", &local, &remote],
                false,
            )?;
        }
        Ok(())
    }
}

impl Drop for Forward {
    fn drop(&mut self) {
        for local in self.ports.into_iter().filter(|&p| p != 0) {
            let local = format!("tcp:{local}");
            let _ = adb_run(
                &self.adb,
                &["-s", &self.serial, "forward", "--remove", &local],
                false,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helper_command_takes_only_sane_values() {
        let good = "package:/data/app/~~Ab_c==/com.laksa.deskpal-x1-==/base.apk\r\n";
        assert!(apk_path(good).is_some());
        assert!(apk_path("package:/data/app/a;reboot/base.apk").is_none());
        assert!(apk_path("package:/sdcard/base.apk").is_none());
        assert_eq!(version_code("  versionCode=36 minSdk=30"), Some(36));
        assert_eq!(version_code("nothing"), None);
    }

    #[test]
    fn only_cabled_phones_are_listed() {
        let text = "List of devices attached\r\n\
            ABC123                 device product:x model:Pixel_8 device:y transport_id:1\r\n\
            DEF456                 unauthorized transport_id:2\r\n\
            192.168.1.9:5555       device model:Wifi\r\n\
            adb-XYZ-1._adb-tls-connect._tcp device model:Wifi\r\n\
            emulator-5554          device model:sdk\r\n\
            GHI789                 offline transport_id:3\r\n";
        let list = parse_devices(text);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].model, "Pixel 8");
        assert!(list[0].authorized);
        assert_eq!(list[1].serial, "DEF456");
        assert!(!list[1].authorized);
    }
}
