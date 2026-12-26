//! Pemasang per pengguna (ADR-020): berkas yang sama dengan client. Bila namanya
//! `deskpal-setup-...`, ia memasang salinan dirinya ke folder yang dipakai versi C++, sehingga
//! upgrade tidak menyentuh data pairing. Tanpa admin, autostart, atau perubahan firewall.

use std::io::Write;
use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, IPersistFile,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
    REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegSetValueExW,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_YESNO, MESSAGEBOX_STYLE,
    MessageBoxW,
};
use windows::core::{HSTRING, Interface, PCWSTR, w};

use crate::brand::PRODUCT_NAME;
use crate::error::{Error, Result};

/// Nama executable terpasang; sama dengan versi C++ agar upgrade menggantikannya.
pub const INSTALLED_EXE: &str = "deskpal-client.exe";
const FILES: [&str; 3] = [INSTALLED_EXE, "NOTICE.txt", "uninstall.ps1"];
const NOTICE: &str = include_str!("../../../../NOTICE");
const UNINSTALL: &str = include_str!("setup/uninstall.ps1");
/// Menu yang dibuka Deskpal untuk memasang relay di PC ini.
pub const RELAY_MENU: &str = "menu-relay.ps1";

/// Isi paket relay. Hanya `package.ps1` yang menyalakan fitur ini, sesudah relay dibangun.
#[cfg(feature = "bundle-relay")]
const RELAY_FILES: &[(&str, &[u8])] = &[
    (
        "deskpal-relay.exe",
        include_bytes!(env!("DESKPAL_RELAY_EXE")),
    ),
    (
        RELAY_MENU,
        include_bytes!("../../../../tools/relay-kantor/menu-relay.ps1"),
    ),
    (
        "pasang.ps1",
        include_bytes!("../../../../tools/relay-kantor/pasang.ps1"),
    ),
    (
        "tambah-pengguna.ps1",
        include_bytes!("../../../../tools/relay-kantor/tambah-pengguna.ps1"),
    ),
    (
        "cabut-pengguna.ps1",
        include_bytes!("../../../../tools/relay-kantor/cabut-pengguna.ps1"),
    ),
    (
        "hapus.ps1",
        include_bytes!("../../../../tools/relay-kantor/hapus.ps1"),
    ),
];
#[cfg(not(feature = "bundle-relay"))]
const RELAY_FILES: &[(&str, &[u8])] = &[];

const UNINSTALL_KEY: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Laksa.Deskpal");

/// `true` bila berkas yang dijalankan adalah paket pemasang.
pub fn is_setup(exe: &Path) -> bool {
    exe.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.to_ascii_lowercase().starts_with("deskpal-setup"))
}

fn create_new(path: &Path, bytes: &[u8]) -> Result<()> {
    // Tidak pernah menimpa berkas yang sudah ada saat mengekstrak.
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(bytes)?;
    Ok(())
}

/// Menulis isi pemasangan ke `dir` (dipakai pemasang dan `--extract-only` untuk uji paket).
pub fn extract(exe: &Path, dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    create_new(&dir.join(INSTALLED_EXE), &std::fs::read(exe)?)?;
    create_new(&dir.join("NOTICE.txt"), NOTICE.as_bytes())?;
    let script = UNINSTALL.replace("@PRODUCT@", &PRODUCT_NAME.replace('\'', "''"));
    // Windows PowerShell 5.1 membaca UTF-16 ber-BOM dengan benar.
    let bytes: Vec<u8> = std::iter::once(0xFEFF)
        .chain(script.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    create_new(&dir.join("uninstall.ps1"), &bytes)?;
    for (name, data) in RELAY_FILES {
        create_new(&dir.join(name), data)?;
    }
    Ok(())
}

fn env_dir(name: &str) -> Result<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .ok_or_else(|| Error::Refused(format!("folder pengguna ({name}) tidak ditemukan")))
}

fn all_files() -> impl Iterator<Item = &'static str> {
    FILES.into_iter().chain(RELAY_FILES.iter().map(|f| f.0))
}

/// Menyiapkan berkas di folder sementara lalu memindahkannya, agar kegagalan tidak meninggalkan
/// pemasangan setengah jadi.
fn copy_into(exe: &Path, dir: &Path) -> Result<()> {
    let stage = dir.join("setup-stage");
    if stage.exists() {
        return Err(Error::Refused(format!(
            "Folder sisa pemasangan masih ada: {}. Periksa lalu hapus, kemudian ulangi.",
            stage.display()
        )));
    }
    let result = extract(exe, &stage).and_then(|()| {
        for name in all_files() {
            std::fs::rename(stage.join(name), dir.join(name)).map_err(|_| {
                Error::Refused(format!("Tutup {PRODUCT_NAME} lalu jalankan pemasang lagi."))
            })?;
        }
        Ok(())
    });
    for name in all_files() {
        let _ = std::fs::remove_file(stage.join(name)); // sisa bila gagal
    }
    let _ = std::fs::remove_dir(&stage);
    result
}

fn win<T>(what: &'static str) -> impl FnOnce(windows::core::Error) -> T
where
    T: From<Error>,
{
    move |e| Error::Refused(format!("{what}: {e}")).into()
}

fn shortcut(dir: &Path) -> Result<()> {
    let target = dir.join(INSTALLED_EXE);
    // SAFETY: COM diinisialisasi `run`; string hidup sampai panggilan kembali.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(win::<Error>("membuat pintasan"))?;
        link.SetPath(&HSTRING::from(target.as_os_str()))
            .map_err(win::<Error>("tujuan pintasan"))?;
        link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))
            .map_err(win::<Error>("folder pintasan"))?;
        let menu = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None)
            .map_err(win::<Error>("folder Start Menu"))?;
        let path =
            PathBuf::from(menu.to_string().unwrap_or_default()).join(format!("{PRODUCT_NAME}.lnk"));
        CoTaskMemFree(Some(menu.0.cast()));
        let file: IPersistFile = link.cast().map_err(win::<Error>("menyimpan pintasan"))?;
        file.Save(&HSTRING::from(path.as_os_str()), true)
            .map_err(win::<Error>("menyimpan pintasan"))?;
    }
    Ok(())
}

fn set_value(key: HKEY, name: &str, kind: REG_VALUE_TYPE, data: &[u8]) -> Result<()> {
    // SAFETY: kunci terbuka; data hidup selama panggilan.
    unsafe { RegSetValueExW(key, &HSTRING::from(name), None, kind, Some(data)) }
        .ok()
        .map_err(win::<Error>("mendaftarkan uninstall"))
}

/// Entri "Installed apps" untuk pengguna ini.
fn register(dir: &Path) -> Result<()> {
    let mut key = HKEY::default();
    // SAFETY: parameter keluaran lokal.
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            UNINSTALL_KEY,
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
    }
    .ok()
    .map_err(win::<Error>("mendaftarkan uninstall"))?;
    let system = env_dir("SystemRoot")?;
    let uninstall = format!(
        "\"{}\" -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File \"{}\"",
        system
            .join("System32\\WindowsPowerShell\\v1.0\\powershell.exe")
            .display(),
        dir.join("uninstall.ps1").display()
    );
    let text = |value: &str| -> Vec<u8> {
        value
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect()
    };
    let result = [
        ("DisplayName", PRODUCT_NAME.to_owned()),
        ("DisplayVersion", env!("CARGO_PKG_VERSION").to_owned()),
        ("Publisher", "Laksa".to_owned()),
        ("InstallLocation", dir.display().to_string()),
        ("DisplayIcon", dir.join(INSTALLED_EXE).display().to_string()),
        ("UninstallString", uninstall),
    ]
    .iter()
    .try_for_each(|(name, value)| set_value(key, name, REG_SZ, &text(value)))
    .and_then(|()| set_value(key, "NoModify", REG_DWORD, &1u32.to_le_bytes()))
    .and_then(|()| set_value(key, "NoRepair", REG_DWORD, &1u32.to_le_bytes()));
    // SAFETY: kunci dibuka di atas.
    unsafe {
        let _ = RegCloseKey(key);
    }
    result
}

fn ask(text: &str, style: MESSAGEBOX_STYLE) -> bool {
    // SAFETY: tanpa prasyarat.
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from(PRODUCT_NAME),
            style,
        ) == IDYES
    }
}

/// Alur pemasang interaktif.
pub fn run(exe: &Path) -> Result<()> {
    if !ask(
        crate::lang::tr(
            "Pasang Deskpal di laptop ini?\n\n\
             Tutup Deskpal dulu bila sedang terbuka. Tidak perlu izin admin, dan HP yang sudah\n\
             dipasangkan tetap diingat.",
            "Install Deskpal on this laptop?\n\n\
             Close Deskpal first if it is open. No admin rights needed, and paired phones are\n\
             kept.",
        ),
        MB_YESNO | MB_ICONQUESTION,
    ) {
        return Ok(());
    }
    let result = (|| {
        // SAFETY: inisialisasi COM thread ini.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let dir = env_dir("LOCALAPPDATA")?.join("Programs").join(PRODUCT_NAME);
        std::fs::create_dir_all(&dir)?;
        copy_into(exe, &dir)?;
        shortcut(&dir)?;
        register(&dir)
    })();
    match &result {
        Ok(()) => ask(
            crate::lang::tr(
                "Deskpal sudah terpasang. Buka dari menu Start.\n\n\
                 Berikutnya: pasang aplikasi Deskpal di HP, ikuti 4 langkahnya, lalu sambungkan\n\
                 HP dan laptop ke Wi-Fi yang sama.",
                "Deskpal is installed. Open it from the Start menu.\n\n\
                 Next: install Deskpal on the phone, follow its 4 steps, then connect the phone\n\
                 and laptop to the same Wi-Fi.",
            ),
            MB_OK | MB_ICONINFORMATION,
        ),
        Err(e) => ask(&e.to_string(), MB_OK | MB_ICONERROR),
    };
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("deskpal-setup-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn only_setup_named_files_install() {
        assert!(is_setup(Path::new("C:\\x\\Deskpal-Setup-0.10.0-x64.exe")));
        assert!(!is_setup(Path::new("C:\\x\\deskpal-client.exe")));
        assert!(!is_setup(Path::new("C:\\x\\deskpal-client-rs.exe")));
    }

    #[test]
    fn upgrade_replaces_files_and_keeps_others() {
        let root = temporary("upgrade");
        let (old, new, dir) = (root.join("old.exe"), root.join("new.exe"), root.join("app"));
        std::fs::write(&old, b"versi lama").unwrap();
        std::fs::write(&new, b"versi baru").unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("catatan-pengguna.txt"), b"x").unwrap();
        copy_into(&old, &dir).unwrap();
        copy_into(&new, &dir).unwrap();
        assert_eq!(
            std::fs::read(dir.join(INSTALLED_EXE)).unwrap(),
            b"versi baru"
        );
        assert!(dir.join("catatan-pengguna.txt").exists());
        assert!(!dir.join("setup-stage").exists());
        let script = std::fs::read(dir.join("uninstall.ps1")).unwrap();
        assert_eq!(&script[..2], [0xFF, 0xFE]);
        // Ekstraksi ke folder yang sudah terisi harus ditolak.
        assert!(extract(&old, &dir).is_err());
        assert_eq!(
            std::fs::read(dir.join(INSTALLED_EXE)).unwrap(),
            b"versi baru"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
