//! Jendela pemilih HP (ADR-016), setara `ui/ConnectionWindow.cpp`. Nama dan status dari jaringan
//! tidak membuktikan identitas: HP tersimpan diikat ke sidik jarinya saat TLS.

use std::cell::{Cell, RefCell};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use link_security::TrustStore;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DT_CENTER, DT_END_ELLIPSIS, DT_SINGLELINE, DT_VCENTER,
    DT_WORDBREAK, DeleteObject, EndPaint, FillRect, HBRUSH, HDC, HFONT, HGDIOBJ, InflateRect,
    InvalidateRect, PAINTSTRUCT, SelectObject, SetBkColor, SetBkMode, SetTextColor, TRANSPARENT,
    UpdateWindow,
};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRect, BS_OWNERDRAW, CW_USEDEFAULT, CreateWindowExW, DI_NORMAL, DefWindowProcW,
    DestroyWindow, DispatchMessageW, DrawIconEx, GWLP_USERDATA, GetMessageW, GetWindowLongPtrW,
    GetWindowTextW, HICON, HMENU, IDC_ARROW, IMAGE_ICON, IsDialogMessageW, IsWindow,
    LR_DEFAULTCOLOR, LoadCursorW, LoadIconW, LoadImageW, MSG, PostMessageW, PostQuitMessage,
    RegisterClassExW, SW_HIDE, SW_SHOW, SW_SHOWNORMAL, SendMessageW, SetTimer, SetWindowLongPtrW,
    SetWindowTextW, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE,
    WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DRAWITEM,
    WM_PAINT, WM_SETFONT, WM_TIMER, WNDCLASSEXW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN,
    WS_EX_APPWINDOW, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::{Result, drain_quit, instance, theme, win};
use crate::brand::PRODUCT_NAME;
use crate::discovery::{self, DiscoveredPhone};
use crate::usb;
use link_proto::hello_flag;
use link_proto::relay::{Code, LAPTOP_CODE};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::core::PWSTR;

const CLASS: PCWSTR = w!("DeskpalConnectionWindow");
const SCAN_DONE: u32 = WM_APP + 40;

const CONNECT: usize = 1; // IDOK: Enter
const CANCEL: usize = 2; // IDCANCEL: Esc
const PHONES: usize = 100;
const REFRESH: usize = 101;
const ADDRESS: usize = 102;
const PAIR: usize = 103;
const AUDIO: usize = 104;
const FULLSCREEN: usize = 105;
const FPS: usize = 106;
const SHOW_ADDRESS: usize = 108;
const SHOW_SETTINGS: usize = 109;
const SHOW_GUIDE: usize = 110;
const LANGUAGE: usize = 111;
const CREDIT: usize = 112;
const INVITE: usize = 113;
const RELAY: usize = 114;
const TAB_WIFI: usize = 115;
const TAB_USB: usize = 116;
const MODE_DESKTOP: usize = 117;
const MODE_MIRROR: usize = 118;
const INSTALL_ADB: usize = 119;

/// Jeda pemeriksaan kabel otomatis (ms).
const USB_POLL_MS: u32 = 3000;
/// Pilihan jalur dan mode yang diingat antar pemakaian, di folder data.
const PREFS_FILE: &str = "picker.txt";

fn relay_menu() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.with_file_name(crate::setup::RELAY_MENU)).filter(|p| p.is_file())
}

/// Panduan sambungan; kalimatnya sama dengan panduan di aplikasi HP.
fn guide() -> &'static str {
    crate::lang::tr(
        "LEWAT WI-FI YANG SAMA\n\
1. Sambungkan HP dan laptop ke Wi-Fi yang sama, matikan VPN.\n\
2. Buka aplikasi di HP.\n\
3. Di sini pilih HP Anda, lalu tekan Sambungkan.\n\
4. Cocokkan kode 6 angka, lalu di HP pilih Percayai.\n\
HP tidak muncul? Pilih Ketik alamat HP; alamatnya ada di Beranda HP.\n\n\
LEWAT KABEL USB\n\
Nyalakan USB debugging di Opsi pengembang HP, colok kabel, pilih Izinkan di HP, \
lalu di sini buka tab Kabel USB.\n\n\
DARI JARINGAN LAIN\n\
Perlu server relay sendiri yang memberi kode HP dan kode laptop. \
Pasangkan dulu lewat Wi-Fi, tempel kode HP di Pengaturan HP bagian Jaringan lain, \
lalu di sini pilih Ketik alamat HP dan tempel kode laptop.\n\n\
TAMPILKAN DI TV\n\
TV tidak memakai laptop ini. Sambungkan HP ke TV lewat layar nirkabel, \
lalu di HP buka Pengaturan, TV, Tampilkan di TV.",
        "OVER THE SAME WI-FI\n\
1. Connect phone and laptop to the same Wi-Fi, turn off VPN.\n\
2. Open the app on the phone.\n\
3. Here choose your phone, then press Connect.\n\
4. Compare the 6-digit code, then choose Trust on the phone.\n\
Phone not listed? Choose Enter phone address; the address is on the phone's Home.\n\n\
OVER A USB CABLE\n\
Turn on USB debugging in the phone's Developer options, plug in the cable, tap Allow on the phone, \
then open the USB cable tab here.\n\n\
FROM ANOTHER NETWORK\n\
You need your own relay server, which gives a phone code and a laptop code. \
Pair over Wi-Fi first, paste the phone code in the phone's Settings under Other networks, \
then here choose Enter phone address and paste the laptop code.\n\n\
SHOW ON A TV\n\
The TV does not use this laptop. Connect the phone to the TV with wireless display, \
then on the phone open Settings, TV, Show on TV.",
    )
}

/// Ukuran area klien pada 96 DPI.
const WIDTH: i32 = 640;
const HEIGHT: i32 = 688;

/// Isi jendela: satu tujuan per layar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Phones,
    Address,
    Settings,
}

const LB_ADDSTRING: u32 = 0x180;
const LB_RESETCONTENT: u32 = 0x184;
const LB_SETCURSEL: u32 = 0x186;
const LB_GETCURSEL: u32 = 0x188;
const LB_SETITEMHEIGHT: u32 = 0x1A0;
const EM_SETLIMITTEXT: u32 = 0xC5;
const EM_SETCUEBANNER: u32 = 0x1501;

/// Hasil pencarian dari thread DNS-SD.
type Found = std::result::Result<Vec<DiscoveredPhone>, String>;

/// Satu hasil thread pencarian; `network` kosong bila hanya kabel yang diperiksa.
struct Scanned {
    network: Option<Found>,
    usb: usb::Scan,
}

/// Satu baris daftar HP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Row {
    pub title: String,
    pub detail: String,
    /// Terlihat di jaringan pada pencarian terakhir.
    pub online: bool,
    pub host: String,
    /// Port control yang diiklankan; `None` = default.
    pub port: Option<u16>,
    /// Sidik jari penuh HP tepercaya.
    pub fingerprint: Option<String>,
    /// Nomor seri adb untuk HP yang tersambung kabel.
    pub usb: Option<String>,
}

/// Baris untuk HP di kabel.
fn usb_rows(scan: &usb::Scan) -> Vec<Row> {
    scan.devices
        .iter()
        .map(|d| Row {
            title: if d.model.is_empty() {
                crate::lang::tr("HP Android", "Android phone").into()
            } else {
                d.model.clone()
            },
            detail: if d.authorized {
                crate::lang::tr(
                    "Kabel USB · siap disambungkan",
                    "USB cable · ready to connect",
                )
                .into()
            } else {
                crate::lang::tr(
                    "Di HP, tekan Izinkan pada dialog USB debugging",
                    "On the phone, tap Allow in the USB debugging dialog",
                )
                .into()
            },
            online: d.authorized,
            host: "127.0.0.1".into(),
            port: None,
            fingerprint: None,
            usb: Some(d.serial.clone()),
        })
        .collect()
}

/// Kode laptop disimpan di samping `trusted.dat`; isinya rahasia milik pengguna ini.
const CODE_FILE: &str = crate::invite::LAPTOP_FILE;
fn internet_name() -> &'static str {
    crate::lang::tr("HP lewat internet", "Phone over the internet")
}

fn saved_code(trust_path: &std::path::Path) -> Option<String> {
    // Selama HP belum menerima undangan (ADR-025), sambungan lewat internet pasti gagal.
    if crate::invite::pending(trust_path.parent()?).is_some() {
        return None;
    }
    let text = std::fs::read_to_string(trust_path.with_file_name(CODE_FILE)).ok()?;
    Code::parse(LAPTOP_CODE, &text).map(|_| text.trim().to_owned())
}

fn internet_row(code: String) -> Row {
    Row {
        title: internet_name().into(),
        detail: crate::lang::tr(
            "Jaringan berbeda, lewat server relay",
            "Different network, through the relay server",
        )
        .into(),
        online: true,
        host: code,
        port: None,
        fingerprint: None,
        usb: None,
    }
}

/// HP tersimpan, diperbarui dengan yang ditemukan di jaringan; HP baru ditambahkan di belakang.
fn rows(trust: &TrustStore, found: &[DiscoveredPhone]) -> Vec<Row> {
    // Alamat bersama (mis. 127.0.0.1) tidak mengenali HP: tiap sertifikat satu baris.
    let mut rows: Vec<Row> = trust
        .phones()
        .iter()
        .filter(|p| !p.last_host.is_empty())
        .map(|p| Row {
            title: p.name.clone(),
            detail: crate::lang::tr(
                "Pernah tersambung · belum terlihat di jaringan",
                "Connected before · not seen on the network yet",
            )
            .into(),
            online: false,
            host: p.last_host.clone(),
            port: None,
            fingerprint: Some(p.fingerprint_hex.clone()),
            usb: None,
        })
        .collect();
    for phone in found {
        let known = trust.find_by_prefix(&phone.fp_prefix);
        let fingerprint = known.map(|k| k.fingerprint_hex.clone());
        let row = Row {
            title: known.map_or_else(|| phone.name.clone(), |k| k.name.clone()),
            detail: if known.is_some() {
                crate::lang::tr("Siap disambungkan", "Ready to connect").into()
            } else {
                crate::lang::tr("HP baru · siap dipasangkan", "New phone · ready to pair").into()
            },
            online: true,
            host: phone.host.clone(),
            port: Some(phone.port),
            fingerprint,
            usb: None,
        };
        match rows
            .iter_mut()
            .find(|r| row.fingerprint.is_some() && r.fingerprint == row.fingerprint)
        {
            Some(existing) => *existing = row,
            None => rows.push(row),
        }
    }
    rows
}

/// Pilihan pengguna di jendela; bertahan antar sesi selama aplikasi terbuka.
#[derive(Debug, Clone)]
pub(super) struct Choice {
    pub audio: bool,
    pub fullscreen: bool,
    /// 0 = otomatis.
    pub fps: u16,
    /// Diisi saat crate::lang::tr("Sambungkan", "Connect") ditekan.
    pub name: String,
    pub host: String,
    pub port: Option<u16>,
    pub fingerprint: Option<String>,
    pub pair: bool,
    /// Nomor seri adb bila disambungkan lewat kabel.
    pub usb: Option<String>,
    /// `hello_flag::DESKTOP` atau `MIRROR`.
    pub mode: u8,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            audio: true,
            fullscreen: false,
            fps: 0,
            name: String::new(),
            host: String::new(),
            port: None,
            fingerprint: None,
            pair: false,
            usb: None,
            mode: hello_flag::DESKTOP,
        }
    }
}

struct Picker {
    hwnd: Cell<HWND>,
    scale: f32,
    /// 0 isi, 1 judul, 2 kecil, 3 nama, 4 label.
    fonts: [HFONT; 5],
    background: HBRUSH,
    choice: RefCell<Choice>,
    accepted: Cell<bool>,
    rows: RefCell<Vec<Row>>,
    /// Baris yang terakhir dipilih; alamatnya disalin ke kotak alamat.
    selected: RefCell<Option<Row>>,
    scan: RefCell<Option<Receiver<Scanned>>>,
    /// Tab "Kabel USB" sedang dipilih.
    usb_tab: Cell<bool>,
    usb: RefCell<usb::Scan>,
    found: RefCell<Vec<DiscoveredPhone>>,
    trust_path: std::path::PathBuf,
    view: Cell<View>,
    status: RefCell<String>,
}

impl Drop for Picker {
    fn drop(&mut self) {
        // SAFETY: jendela sudah hancur; objek GDI milik struct ini.
        unsafe {
            for font in self.fonts {
                let _ = DeleteObject(font.into());
            }
            let _ = DeleteObject(self.background.into());
        }
    }
}

impl Picker {
    fn s(&self, n: i32) -> i32 {
        (n as f32 * self.scale) as i32
    }

    fn child(&self, class: PCWSTR, text: &str, id: usize, at: [i32; 4], style: u32) -> HWND {
        // SAFETY: kontrol anak dari jendela milik thread ini.
        unsafe {
            let control = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                &HSTRING::from(text),
                WINDOW_STYLE(style) | WS_CHILD | WS_VISIBLE,
                self.s(at[0]),
                self.s(at[1]),
                self.s(at[2]),
                self.s(at[3]),
                Some(self.hwnd.get()),
                Some(HMENU(std::ptr::without_provenance_mut(id))),
                Some(instance()),
                None,
            )
            .unwrap_or_default();
            SendMessageW(
                control,
                WM_SETFONT,
                Some(WPARAM(self.fonts[0].0 as usize)),
                Some(LPARAM(1)),
            );
            control
        }
    }

    fn item(&self, id: usize) -> HWND {
        // SAFETY: jendela milik thread ini.
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::GetDlgItem(Some(self.hwnd.get()), id as i32)
                .unwrap_or_default()
        }
    }

    fn redraw(&self) {
        // SAFETY: jendela milik thread ini.
        let _ = unsafe { InvalidateRect(Some(self.hwnd.get()), None, true) };
    }

    /// Ganti bahasa: teks tombol dipasang ulang dan daftar HP disusun lagi.
    fn switch_language(&self) {
        crate::lang::set(
            self.trust_path
                .parent()
                .unwrap_or(std::path::Path::new(".")),
            !crate::lang::english(),
        );
        for (id, text) in [
            (REFRESH, crate::lang::tr("Cari ulang", "Search again")),
            (CONNECT, crate::lang::tr("Sambungkan", "Connect")),
            (
                INSTALL_ADB,
                crate::lang::tr("Pasang adb (lewat winget)", "Install adb (with winget)"),
            ),
            (SHOW_GUIDE, crate::lang::tr("Panduan", "Guide")),
        ] {
            // SAFETY: tombol milik jendela ini.
            let _ = unsafe { SetWindowTextW(self.item(id), &HSTRING::from(text)) };
        }
        self.layout();
        self.start_scan();
    }

    fn status(&self, text: &str) {
        *self.status.borrow_mut() = text.to_owned();
        self.redraw();
    }

    fn create(&self) {
        let button = |text: &str, id: usize, at: [i32; 4]| {
            self.child(
                w!("BUTTON"),
                text,
                id,
                at,
                WS_TABSTOP.0 | BS_OWNERDRAW as u32,
            );
        };
        button(
            crate::lang::tr("Cari ulang", "Search again"),
            REFRESH,
            [488, 150, 120, 34],
        );
        // LBS_NOTIFY | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT
        let list = self.child(
            w!("LISTBOX"),
            "",
            PHONES,
            [32, 214, 576, 172],
            WS_TABSTOP.0 | WS_VSCROLL.0 | 0x0001 | 0x0010 | 0x0040 | 0x0100,
        );
        // SAFETY: pesan ke kontrol daftar yang baru dibuat.
        unsafe {
            SendMessageW(
                list,
                LB_SETITEMHEIGHT,
                Some(WPARAM(0)),
                Some(LPARAM(self.s(84) as isize)),
            )
        };
        // ES_AUTOHSCROLL
        let address = self.child(
            w!("EDIT"),
            "",
            ADDRESS,
            [48, 230, 544, 26],
            WS_TABSTOP.0 | 0x0080,
        );
        let cue = HSTRING::from(crate::lang::tr(
            "Contoh: 192.168.1.3",
            "Example: 192.168.1.3",
        ));
        // SAFETY: teks petunjuk hidup sampai SendMessage kembali.
        unsafe {
            SendMessageW(address, EM_SETLIMITTEXT, Some(WPARAM(511)), Some(LPARAM(0)));
            SendMessageW(
                address,
                EM_SETCUEBANNER,
                Some(WPARAM(1)),
                Some(LPARAM(cue.as_ptr() as isize)),
            );
        }
        for (index, (id, title)) in [
            (
                AUDIO,
                crate::lang::tr("Suara HP ke laptop", "Phone sound to laptop"),
            ),
            (FULLSCREEN, crate::lang::tr("Layar penuh", "Full screen")),
            (
                FPS,
                crate::lang::tr("Kelancaran gerak", "Motion smoothness"),
            ),
            (PAIR, crate::lang::tr("Pasangkan ulang", "Pair again")),
            (LANGUAGE, "Bahasa / Language"),
        ]
        .into_iter()
        .enumerate()
        {
            button(title, id, [32, 218 + index as i32 * 70, 576, 62]);
        }
        button(
            crate::lang::tr("Buka undangan internet…", "Open internet invitation…"),
            INVITE,
            [32, 362, 576, 30],
        );
        button(
            crate::lang::tr("Sambungkan", "Connect"),
            CONNECT,
            [32, 516, 576, 50],
        );
        button(
            crate::lang::tr("Ketik alamat HP", "Enter phone address"),
            SHOW_ADDRESS,
            [24, 606, 200, 34],
        );
        button(
            crate::lang::tr("Pengaturan", "Settings"),
            SHOW_SETTINGS,
            [476, 606, 140, 34],
        );
        button(
            crate::lang::tr("Panduan", "Guide"),
            SHOW_GUIDE,
            [260, 606, 120, 34],
        );
        button("Server internet…", RELAY, [24, 606, 200, 34]);
        button(super::credit::TEXT, CREDIT, [170, 650, 300, 30]);
        button("Wi-Fi", TAB_WIFI, [32, 100, 286, 40]);
        button("USB", TAB_USB, [322, 100, 286, 40]);
        button("Desktop", MODE_DESKTOP, [32, 440, 284, 62]);
        button("Mirror", MODE_MIRROR, [324, 440, 284, 62]);
        button(
            crate::lang::tr("Pasang adb (lewat winget)", "Install adb (with winget)"),
            INSTALL_ADB,
            [180, 340, 280, 36],
        );
        self.restore();
        self.fill();
        self.layout();
        self.start_scan();
    }

    /// Menampilkan hanya kontrol milik layar yang aktif.
    fn layout(&self) {
        let view = self.view.get();
        let phones = view == View::Phones;
        let empty = self.rows.borrow().is_empty();
        let settings = view == View::Settings;
        for (id, visible) in [
            (REFRESH, phones),
            (TAB_WIFI, phones),
            (TAB_USB, phones),
            (MODE_DESKTOP, !settings),
            (MODE_MIRROR, !settings),
            (
                INSTALL_ADB,
                phones && empty && self.usb_tab.get() && !self.usb.borrow().adb,
            ),
            (PHONES, phones && !empty),
            (ADDRESS, view == View::Address),
            (INVITE, view == View::Address),
            (AUDIO, settings),
            (FULLSCREEN, settings),
            (FPS, settings),
            (PAIR, settings),
            (LANGUAGE, settings),
            (CONNECT, view == View::Address || phones && !empty),
            (SHOW_ADDRESS, !settings),
            (SHOW_SETTINGS, view != View::Address),
            (SHOW_GUIDE, true),
            // Hanya pemasangan dari paket yang membawa berkas relay.
            (RELAY, settings && relay_menu().is_some()),
        ] {
            // SAFETY: kontrol milik jendela ini.
            let _ = unsafe { ShowWindow(self.item(id), if visible { SW_SHOW } else { SW_HIDE }) };
        }
        for (id, text) in [
            (
                SHOW_ADDRESS,
                if phones {
                    crate::lang::tr("Ketik alamat HP", "Enter phone address")
                } else {
                    crate::lang::tr("‹  Daftar HP", "‹  Phone list")
                },
            ),
            (
                SHOW_SETTINGS,
                if settings {
                    crate::lang::tr("Selesai", "Done")
                } else {
                    crate::lang::tr("Pengaturan", "Settings")
                },
            ),
        ] {
            // SAFETY: tombol milik jendela ini.
            let _ = unsafe { SetWindowTextW(self.item(id), &HSTRING::from(text)) };
        }
        // Tombol gambar-sendiri tidak ikut tergambar ulang bersama induknya: tab yang tidak
        // diklik akan tetap tampak aktif.
        for id in [TAB_WIFI, TAB_USB] {
            // SAFETY: tombol milik jendela ini.
            let _ = unsafe { InvalidateRect(Some(self.item(id)), None, true) };
        }
        self.redraw();
    }

    fn show_view(&self, view: View) {
        self.view.set(view);
        // Alamat yang diketik tidak boleh terbawa saat kembali ke daftar.
        if view == View::Phones {
            self.select();
        }
        self.layout();
        let focus = match view {
            View::Phones => PHONES,
            View::Address => ADDRESS,
            View::Settings => AUDIO,
        };
        // SAFETY: kontrol milik jendela ini.
        let _ = unsafe { SetFocus(Some(self.item(focus))) };
    }

    /// Kembali dari sesi: alamat terakhir tetap terisi dan tetap terikat ke sidik jarinya.
    fn restore(&self) {
        let choice = self.choice.borrow();
        if choice.host.is_empty() || choice.usb.is_some() {
            return;
        }
        // SAFETY: kotak alamat milik jendela ini.
        let _ = unsafe { SetWindowTextW(self.item(ADDRESS), &HSTRING::from(&choice.host)) };
        *self.selected.borrow_mut() = Some(Row {
            title: choice.name.clone(),
            detail: String::new(),
            online: false,
            host: choice.host.clone(),
            port: choice.port,
            fingerprint: choice.fingerprint.clone(),
            usb: None,
        });
    }

    /// Menampilkan HP tersimpan + hasil pencarian, atau HP di kabel.
    fn fill(&self) {
        let trust = TrustStore::load_from(&self.trust_path).unwrap_or_else(|e| {
            println!("daftar HP tepercaya tidak bisa dibaca: {e}");
            TrustStore::default()
        });
        let list = self.item(PHONES);
        let new = if self.usb_tab.get() {
            usb_rows(&self.usb.borrow())
        } else {
            let mut new = rows(&trust, &self.found.borrow());
            if let Some(code) = saved_code(&self.trust_path) {
                new.push(internet_row(code));
            }
            new
        };
        let titles: Vec<HSTRING> = new.iter().map(|r| HSTRING::from(&r.title)).collect();
        *self.rows.borrow_mut() = new;
        // SAFETY: pesan ke kontrol daftar; string hidup sampai SendMessage kembali.
        unsafe {
            SendMessageW(list, LB_RESETCONTENT, None, None);
            for title in &titles {
                SendMessageW(
                    list,
                    LB_ADDSTRING,
                    None,
                    Some(LPARAM(title.as_ptr() as isize)),
                );
            }
        }
        // Satu klik cukup: baris yang dipilih sebelumnya, atau yang pertama, langsung terpilih.
        let index = {
            let rows = self.rows.borrow();
            self.selected
                .borrow()
                .as_ref()
                .and_then(|old| {
                    rows.iter().position(|r| {
                        r.usb == old.usb
                            && r.fingerprint == old.fingerprint
                            && (r.fingerprint.is_some() || r.host == old.host)
                    })
                })
                .or((!rows.is_empty()).then_some(0))
        };
        if let Some(index) = index {
            // SAFETY: pesan ke kontrol daftar.
            unsafe { SendMessageW(list, LB_SETCURSEL, Some(WPARAM(index)), None) };
            self.select();
        }
    }

    fn start_scan(&self) {
        self.scan_for(true);
    }

    /// `network` = cari juga lewat DNS-SD; tanpa itu hanya kabel yang diperiksa, tanpa status.
    fn scan_for(&self, network: bool) {
        if self.scan.borrow().is_some() {
            return;
        }
        if network {
            // SAFETY: tombol milik jendela ini.
            unsafe {
                let _ = EnableWindow(self.item(REFRESH), false);
            }
            self.status(if self.usb_tab.get() {
                crate::lang::tr("Memeriksa kabel USB…", "Checking the USB cable…")
            } else {
                crate::lang::tr(
                    "Mencari HP di jaringan…",
                    "Searching the network for phones…",
                )
            });
        }
        let (tx, rx) = channel();
        *self.scan.borrow_mut() = Some(rx);
        let hwnd = self.hwnd.get().0 as usize;
        std::thread::spawn(move || {
            let cable = std::thread::spawn(usb::scan);
            let found = network.then(|| {
                discovery::discover(Duration::from_millis(2500)).map_err(|e| e.to_string())
            });
            let result = Scanned {
                network: found,
                usb: cable.join().unwrap_or_default(),
            };
            if tx.send(result).is_ok() {
                // SAFETY: hanya mengirim pesan; gagal bila jendela sudah ditutup.
                let _ = unsafe {
                    PostMessageW(Some(HWND(hwnd as *mut _)), SCAN_DONE, WPARAM(0), LPARAM(0))
                };
            }
        });
    }

    fn scanned(&self) {
        let Some(result) = self
            .scan
            .borrow()
            .as_ref()
            .and_then(|rx| rx.try_recv().ok())
        else {
            return;
        };
        *self.scan.borrow_mut() = None;
        // SAFETY: tombol milik jendela ini.
        unsafe {
            let _ = EnableWindow(self.item(REFRESH), true);
        }
        let changed = self.usb.borrow().devices != result.usb.devices
            || self.usb.borrow().adb != result.usb.adb;
        *self.usb.borrow_mut() = result.usb;
        let failed = match result.network {
            Some(Ok(found)) => {
                *self.found.borrow_mut() = found;
                false
            }
            Some(Err(e)) => {
                println!("{e}");
                self.found.borrow_mut().clear();
                true
            }
            // Pemeriksaan kabel berkala: diam bila tidak ada yang berubah.
            None if !changed => return,
            None => false,
        };
        self.fill();
        self.status(if failed && !self.usb_tab.get() {
            crate::lang::tr(
                "Pencarian otomatis tidak tersedia. Pilih Ketik alamat HP.",
                "Automatic search is unavailable. Choose Enter phone address.",
            )
        } else {
            ""
        });
        self.layout();
    }

    /// Pindah tab Wi-Fi / Kabel USB.
    fn show_transport(&self, usb: bool) {
        self.usb_tab.set(usb);
        *self.selected.borrow_mut() = None;
        self.save_prefs();
        self.fill();
        self.status("");
        self.layout();
        self.start_scan();
    }

    fn set_mode(&self, mode: u8) {
        self.choice.borrow_mut().mode = mode;
        self.save_prefs();
        self.redraw();
        for id in [MODE_DESKTOP, MODE_MIRROR] {
            // SAFETY: gambar ulang tombol.
            let _ = unsafe { InvalidateRect(Some(self.item(id)), None, true) };
        }
    }

    fn save_prefs(&self) {
        let text = format!(
            "{} {}",
            u8::from(self.usb_tab.get()),
            self.choice.borrow().mode
        );
        if let Err(e) = std::fs::write(self.trust_path.with_file_name(PREFS_FILE), text) {
            println!("pilihan tidak bisa disimpan: {e}");
        }
    }

    /// Memasang adb dengan winget di jendela perintah yang terlihat; pengguna menyetujui sendiri.
    fn install_adb(&self) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let cmd = std::path::PathBuf::from(root).join("System32\\cmd.exe");
        // SAFETY: semua string hidup sampai panggilan kembali.
        let result = unsafe {
            ShellExecuteW(
                Some(self.hwnd.get()),
                w!("open"),
                &HSTRING::from(cmd.as_os_str()),
                w!("/k winget install -e --id Google.PlatformTools"),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        self.status(if result.0 as usize <= 32 {
            crate::lang::tr(
                "Jendela pemasangan tidak bisa dibuka.",
                "The installer window could not be opened.",
            )
        } else {
            crate::lang::tr(
                "Sesudah winget selesai, HP muncul di sini otomatis.",
                "When winget finishes, the phone appears here automatically.",
            )
        });
    }

    fn select(&self) {
        // Hasil pencarian tidak boleh menimpa alamat yang sedang diketik.
        if self.view.get() == View::Address {
            return;
        }
        // SAFETY: pesan ke kontrol daftar.
        let index = unsafe { SendMessageW(self.item(PHONES), LB_GETCURSEL, None, None) }.0;
        let row = usize::try_from(index)
            .ok()
            .and_then(|i| self.rows.borrow().get(i).cloned());
        if let Some(row) = row {
            if row.usb.is_none() {
                // SAFETY: kotak alamat milik jendela ini.
                let _ = unsafe { SetWindowTextW(self.item(ADDRESS), &HSTRING::from(&row.host)) };
            }
            *self.selected.borrow_mut() = Some(row);
            self.redraw();
        }
    }

    /// Membuka jendela pemasangan relay sebagai Administrator (Windows menanyakan izinnya).
    fn open_relay(&self) {
        let Some(menu) = relay_menu() else { return };
        let english = if crate::lang::english() { " -En" } else { "" };
        let arguments = HSTRING::from(format!(
            "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"{}\"{english}",
            menu.display()
        ));
        // Jalur penuh: proses berhak admin tidak boleh dicari lewat PATH.
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let powershell = std::path::PathBuf::from(root)
            .join("System32\\WindowsPowerShell\\v1.0\\powershell.exe");
        // SAFETY: semua string hidup sampai panggilan kembali.
        let result = unsafe {
            ShellExecuteW(
                Some(self.hwnd.get()),
                w!("runas"),
                &HSTRING::from(powershell.as_os_str()),
                &arguments,
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        // Nilai sampai 32 berarti gagal, termasuk izin admin yang ditolak.
        if result.0 as usize <= 32 {
            self.status(crate::lang::tr(
                "Server internet tidak dibuka. Izin administrator diperlukan.",
                "The internet server was not opened. Administrator permission is required.",
            ));
        }
    }

    /// Memilih berkas undangan relay (ADR-025).
    fn open_invite(&self) {
        let mut path = [0u16; 1024];
        let filter: Vec<u16> = "Deskpal (*.deskpal)\0*.deskpal\0\0"
            .encode_utf16()
            .collect();
        let mut dialog = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: self.hwnd.get(),
            lpstrFilter: PCWSTR(filter.as_ptr()),
            lpstrFile: PWSTR(path.as_mut_ptr()),
            nMaxFile: path.len() as u32,
            Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
            ..Default::default()
        };
        // SAFETY: filter dan buffer hidup selama dialog modal.
        if !unsafe { GetOpenFileNameW(&mut dialog) }.as_bool() {
            return;
        }
        let length = path.iter().position(|&c| c == 0).unwrap_or(path.len());
        let file = std::path::PathBuf::from(String::from_utf16_lossy(&path[..length]));
        let dir = self
            .trust_path
            .parent()
            .unwrap_or(std::path::Path::new("."));
        match crate::invite::import(&file, dir) {
            Ok(_) => {
                self.show_view(View::Phones);
                self.start_scan();
                super::guide_box(
                    self.hwnd.get(),
                    crate::lang::tr(
                        "Undangan diterima.\n\n1. Pilih HP Anda di Wi-Fi yang sama, lalu Sambungkan.\n\
                         2. Di HP, tekan Izinkan.\n\
                         3. Sesudah itu, dari jaringan lain pilih HP lewat internet.",
                        "Invitation accepted.\n\n1. Choose your phone on the same Wi-Fi, then Connect.\n\
                         2. On the phone, tap Allow.\n\
                         3. After that, from another network choose Phone over the internet.",
                    ),
                );
            }
            Err(e) => self.status(&e.to_string()),
        }
    }

    fn connect(&self) {
        // Enter di layar lain tidak boleh diam-diam menyambung.
        if self.view.get() == View::Settings
            || self.view.get() == View::Phones && self.rows.borrow().is_empty()
        {
            return;
        }
        if self.view.get() == View::Phones && self.usb_tab.get() {
            self.connect_cable();
            return;
        }
        let address = self.item(ADDRESS);
        let mut text = [0u16; 512];
        // SAFETY: buffer lokal.
        let length = unsafe { GetWindowTextW(address, &mut text) };
        let host = String::from_utf16_lossy(&text[..length.max(0) as usize])
            .trim()
            .to_owned();
        let internet = Code::parse(LAPTOP_CODE, &host).is_some();
        if internet {
            let path = self.trust_path.with_file_name(CODE_FILE);
            if let Err(e) = std::fs::write(path, &host) {
                println!("kode internet tidak bisa disimpan: {e}");
            }
        } else if !valid_host(&host) {
            self.show_view(View::Address);
            self.status(crate::lang::tr(
                "Ketik alamat HP tanpa spasi atau port, contoh: 192.168.1.3",
                "Enter the phone address without spaces or port, e.g. 192.168.1.3",
            ));
            return;
        }
        {
            let selected = self.selected.borrow();
            let same = selected.as_ref().filter(|r| r.host == host);
            let mut choice = self.choice.borrow_mut();
            choice.usb = None;
            choice.name = same.map(|r| r.title.clone()).unwrap_or_default();
            choice.port = same.and_then(|r| r.port);
            choice.fingerprint = same.and_then(|r| r.fingerprint.clone());
            if internet {
                choice.name = internet_name().into();
            }
            choice.host = host;
        }
        self.accepted.set(true);
        // SAFETY: jendela milik thread ini.
        let _ = unsafe { DestroyWindow(self.hwnd.get()) };
    }

    fn connect_cable(&self) {
        let Some(row) = self.selected.borrow().clone() else {
            return;
        };
        let Some(serial) = row.usb else { return };
        if !row.online {
            self.status(&row.detail);
            return;
        }
        {
            let mut choice = self.choice.borrow_mut();
            choice.usb = Some(serial);
            choice.name = row.title;
            choice.host = row.host;
            choice.port = None;
            choice.fingerprint = None;
        }
        self.accepted.set(true);
        // SAFETY: jendela milik thread ini.
        let _ = unsafe { DestroyWindow(self.hwnd.get()) };
    }

    fn command(&self, id: usize, code: u32) {
        let toggle = |change: fn(&mut Choice)| {
            change(&mut self.choice.borrow_mut());
            // SAFETY: gambar ulang tombol.
            unsafe {
                let _ = InvalidateRect(Some(self.item(id)), None, true);
            }
        };
        match id {
            REFRESH => self.start_scan(),
            TAB_WIFI => self.show_transport(false),
            TAB_USB => self.show_transport(true),
            MODE_DESKTOP => self.set_mode(hello_flag::DESKTOP),
            MODE_MIRROR => self.set_mode(hello_flag::MIRROR),
            INSTALL_ADB => self.install_adb(),
            CONNECT => self.connect(),
            // Esc: kembali ke daftar; di daftar, tutup.
            CANCEL if self.view.get() != View::Phones => self.show_view(View::Phones),
            // SAFETY: jendela milik thread ini.
            CANCEL => {
                let _ = unsafe { DestroyWindow(self.hwnd.get()) };
            }
            AUDIO => toggle(|c| c.audio = !c.audio),
            FULLSCREEN => toggle(|c| c.fullscreen = !c.fullscreen),
            PAIR => toggle(|c| c.pair = !c.pair),
            SHOW_GUIDE => super::guide_box(self.hwnd.get(), guide()),
            INVITE => self.open_invite(),
            RELAY => self.open_relay(),
            LANGUAGE => self.switch_language(),
            CREDIT => super::credit::open(),
            SHOW_ADDRESS => self.show_view(if self.view.get() == View::Phones {
                View::Address
            } else {
                View::Phones
            }),
            SHOW_SETTINGS => self.show_view(if self.view.get() == View::Settings {
                View::Phones
            } else {
                View::Settings
            }),
            FPS => toggle(|c| {
                c.fps = match c.fps {
                    0 => 30,
                    30 => 60,
                    _ => 0,
                }
            }),
            // LBN_SELCHANGE 1, LBN_DBLCLK 2
            PHONES if code == 1 || code == 2 => {
                self.select();
                if code == 2 {
                    self.connect();
                }
            }
            _ => {}
        }
    }

    fn rect(&self, left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left: self.s(left),
            top: self.s(top),
            right: self.s(right),
            bottom: self.s(bottom),
        }
    }

    /// Satu baris teks dengan font dan warna tertentu.
    fn write(&self, dc: HDC, value: &str, rc: RECT, font: usize, color: COLORREF) {
        // SAFETY: font hidup selama struct ini; dikembalikan sesudahnya.
        unsafe {
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, color);
            let old = SelectObject(dc, self.fonts[font].into());
            theme::text(dc, value, rc, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
            SelectObject(dc, old);
        }
    }

    fn draw(&self, d: &DRAWITEMSTRUCT) {
        let id = d.CtlID as usize;
        // SAFETY: dc dan rect dari WM_DRAWITEM.
        unsafe { FillRect(d.hDC, &d.rcItem, self.background) };
        match id {
            PHONES => self.draw_phone(d),
            CREDIT => self.draw_credit(d),
            AUDIO | FULLSCREEN | FPS | PAIR | LANGUAGE => self.draw_setting(d),
            TAB_WIFI | TAB_USB => self.draw_tab(d),
            MODE_DESKTOP | MODE_MIRROR => self.draw_mode(d),
            _ => self.draw_button(d),
        }
    }

    fn draw_credit(&self, d: &DRAWITEMSTRUCT) {
        if d.itemState.0 & ODS_FOCUS.0 != 0 {
            theme::card(
                d.hDC,
                &d.rcItem,
                theme::PAPER,
                theme::TEAL,
                self.s(theme::CONTROL_DIAMETER),
            );
        }
        let icon = super::credit::icon_rect(d.rcItem, self.scale);
        super::credit::mark(d.hDC, icon.left, icon.top, icon.right - icon.left, false);
        let mut text = d.rcItem;
        text.left = icon.right + self.s(8);
        self.write(d.hDC, super::credit::TEXT, text, 2, theme::INK);
    }

    fn draw_button(&self, d: &DRAWITEMSTRUCT) {
        let id = d.CtlID as usize;
        let primary = id == CONNECT || id == INSTALL_ADB;
        let link = id == SHOW_ADDRESS || id == SHOW_SETTINGS || id == SHOW_GUIDE || id == RELAY;
        let pressed = d.itemState.0 & ODS_SELECTED.0 != 0;
        let fill = match (primary, pressed) {
            (true, false) => theme::TEAL,
            (true, true) => theme::TEAL_DARK,
            (false, true) => theme::MINT,
            (false, false) if link => theme::PAPER,
            (false, false) => theme::PANEL,
        };
        let focused = d.itemState.0 & ODS_FOCUS.0 != 0;
        let edge = if focused && !primary {
            theme::TEAL
        } else if primary || link {
            fill
        } else {
            theme::LINE
        };
        let radius = self.s(theme::CONTROL_DIAMETER);
        theme::card(d.hDC, &d.rcItem, fill, edge, radius);
        if focused && primary {
            let mut ring = d.rcItem;
            // SAFETY: rect lokal.
            let _ = unsafe { InflateRect(&mut ring, -self.s(4), -self.s(4)) };
            theme::card(
                d.hDC,
                &ring,
                fill,
                theme::PANEL,
                self.s(theme::FOCUS_DIAMETER),
            );
        }
        let mut name = [0u16; 80];
        // SAFETY: buffer lokal.
        let length = unsafe { GetWindowTextW(d.hwndItem, &mut name) };
        let label = String::from_utf16_lossy(&name[..length.max(0) as usize]);
        // SAFETY: atribut teks; font lama dikembalikan.
        unsafe {
            SetBkMode(d.hDC, TRANSPARENT);
            SetTextColor(
                d.hDC,
                if primary {
                    theme::PANEL
                } else if link {
                    theme::TEAL
                } else {
                    theme::INK
                },
            );
            let font = if primary { 3 } else { 0 };
            let old = SelectObject(d.hDC, self.fonts[font].into());
            theme::text(
                d.hDC,
                &label,
                d.rcItem,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            SelectObject(d.hDC, old);
        }
    }

    /// Tab jalur sambungan: Wi-Fi atau kabel, dengan jumlah HP di kabel.
    fn draw_tab(&self, d: &DRAWITEMSTRUCT) {
        let usb = d.CtlID as usize == TAB_USB;
        let active = self.usb_tab.get() == usb;
        let focused = d.itemState.0 & ODS_FOCUS.0 != 0;
        let fill = if active { theme::TEAL } else { theme::PANEL };
        let edge = if active || focused {
            theme::TEAL
        } else {
            theme::LINE
        };
        theme::card(d.hDC, &d.rcItem, fill, edge, self.s(theme::CARD_DIAMETER));
        let cabled = self.usb.borrow().devices.len();
        let label = match (usb, cabled) {
            (false, _) => "Wi-Fi".to_owned(),
            (true, 0) => crate::lang::tr("Kabel USB", "USB cable").to_owned(),
            (true, n) => format!("{}  ·  {n}", crate::lang::tr("Kabel USB", "USB cable")),
        };
        // SAFETY: atribut teks; font lama dikembalikan.
        unsafe {
            SetBkMode(d.hDC, TRANSPARENT);
            SetTextColor(d.hDC, if active { theme::PANEL } else { theme::INK });
            let old = SelectObject(d.hDC, self.fonts[3].into());
            theme::text(
                d.hDC,
                &label,
                d.rcItem,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            SelectObject(d.hDC, old);
        }
    }

    /// Kartu pilihan tampilan: gambar kecil, nama mode, dan artinya.
    fn draw_mode(&self, d: &DRAWITEMSTRUCT) {
        let desktop = d.CtlID as usize == MODE_DESKTOP;
        let wanted = if desktop {
            hello_flag::DESKTOP
        } else {
            hello_flag::MIRROR
        };
        let active = self.choice.borrow().mode == wanted;
        let focused = d.itemState.0 & ODS_FOCUS.0 != 0;
        let fill = if active { theme::MINT } else { theme::PANEL };
        let edge = if active || focused {
            theme::TEAL
        } else {
            theme::LINE
        };
        let card = d.rcItem;
        theme::card(d.hDC, &card, fill, edge, self.s(theme::CARD_DIAMETER));
        let at = |left: i32, top: i32, width: i32, height: i32| RECT {
            left: card.left + self.s(left),
            top: card.top + self.s(top),
            right: card.left + self.s(left + width),
            bottom: card.top + self.s(top + height),
        };
        let ink = if active { theme::TEAL } else { theme::MUTED };
        if desktop {
            theme::card(d.hDC, &at(14, 16, 40, 27), theme::PANEL, ink, self.s(6));
            theme::card(d.hDC, &at(31, 43, 6, 6), ink, ink, 0);
            theme::card(d.hDC, &at(23, 48, 22, 3), ink, ink, 0);
        } else {
            theme::card(d.hDC, &at(23, 12, 23, 40), theme::PANEL, ink, self.s(8));
            theme::card(d.hDC, &at(30, 45, 9, 3), ink, ink, 0);
        }
        let (title, detail) = if desktop {
            (
                "Desktop",
                crate::lang::tr("Layar kerja seperti PC", "A PC-like workspace"),
            )
        } else {
            (
                "Mirror",
                crate::lang::tr("Layar HP apa adanya", "The phone's own screen"),
            )
        };
        self.write(d.hDC, title, at(68, 8, 204, 26), 3, theme::INK);
        self.write(d.hDC, detail, at(68, 33, 204, 22), 2, theme::MUTED);
    }

    /// Kartu HP: titik status, nama, keterangan, dan tanda pilihan.
    fn draw_phone(&self, d: &DRAWITEMSTRUCT) {
        let Some(row) = self.rows.borrow().get(d.itemID as usize).cloned() else {
            return;
        };
        let selected = d.itemState.0 & ODS_SELECTED.0 != 0;
        let mut card = d.rcItem;
        // SAFETY: rect lokal.
        let _ = unsafe { InflateRect(&mut card, -self.s(1), -self.s(4)) };
        let (fill, edge) = if selected {
            (theme::MINT, theme::TEAL)
        } else {
            (theme::PANEL, theme::LINE)
        };
        theme::card(d.hDC, &card, fill, edge, self.s(theme::CARD_DIAMETER));
        let at = |left: i32, top: i32, width: i32, height: i32| RECT {
            left: card.left + self.s(left),
            top: card.top + self.s(top),
            right: card.left + self.s(left + width),
            bottom: card.top + self.s(top + height),
        };
        // Siluet HP sederhana di dalam lingkaran.
        theme::card(
            d.hDC,
            &at(10, 14, 48, 48),
            theme::MINT,
            theme::MINT,
            self.s(48),
        );
        theme::card(
            d.hDC,
            &at(23, 22, 21, 32),
            theme::PANEL,
            theme::TEAL,
            self.s(8),
        );
        self.write(d.hDC, &row.title, at(70, 14, 440, 26), 3, theme::INK);
        let dot = if row.online {
            theme::TEAL
        } else {
            theme::MUTED
        };
        theme::card(d.hDC, &at(70, 49, 8, 8), dot, dot, self.s(8));
        self.write(d.hDC, &row.detail, at(86, 42, 420, 22), 2, theme::MUTED);
        let ring = at(532, 26, 20, 20);
        theme::card(d.hDC, &ring, theme::PANEL, theme::TEAL, self.s(20));
        if selected {
            theme::card(
                d.hDC,
                &at(537, 31, 10, 10),
                theme::TEAL,
                theme::TEAL,
                self.s(10),
            );
        }
    }

    /// Baris pengaturan: judul, penjelasan, dan nilai saat ini.
    fn draw_setting(&self, d: &DRAWITEMSTRUCT) {
        let choice = self.choice.borrow().clone();
        let on_off = |on: bool| {
            if on {
                crate::lang::tr("Aktif", "On")
            } else {
                crate::lang::tr("Mati", "Off")
            }
            .to_owned()
        };
        let (title, detail, value, on) = match d.CtlID as usize {
            AUDIO => (
                crate::lang::tr("Suara HP ke laptop", "Phone sound to laptop"),
                crate::lang::tr(
                    "Audio HP diputar lewat speaker laptop.",
                    "The phone's sound plays on the laptop speakers.",
                ),
                on_off(choice.audio),
                choice.audio,
            ),
            FULLSCREEN => (
                crate::lang::tr("Layar penuh", "Full screen"),
                crate::lang::tr(
                    "Desktop langsung memenuhi layar saat tersambung.",
                    "The desktop fills the screen as soon as it connects.",
                ),
                on_off(choice.fullscreen),
                choice.fullscreen,
            ),
            FPS => (
                crate::lang::tr("Kelancaran gerak", "Motion smoothness"),
                crate::lang::tr(
                    "Otomatis mengikuti monitor laptop.",
                    "Automatic follows the laptop monitor.",
                ),
                if choice.fps == 0 {
                    crate::lang::tr("Otomatis", "Automatic").to_owned()
                } else {
                    format!("{} fps", choice.fps)
                },
                choice.fps != 0,
            ),
            LANGUAGE => (
                "Bahasa / Language",
                crate::lang::tr(
                    "Klik untuk mengganti ke Inggris.",
                    "Click to switch to Indonesian.",
                ),
                crate::lang::tr("Indonesia", "English").to_owned(),
                false,
            ),
            _ => (
                crate::lang::tr("Pasangkan ulang", "Pair again"),
                crate::lang::tr(
                    "Cocokkan kode lagi pada sambungan berikutnya.",
                    "Compare the code again on the next connection.",
                ),
                on_off(choice.pair),
                choice.pair,
            ),
        };
        let focused = d.itemState.0 & ODS_FOCUS.0 != 0;
        let edge = if focused { theme::TEAL } else { theme::LINE };
        let card = d.rcItem;
        theme::card(
            d.hDC,
            &card,
            theme::PANEL,
            edge,
            self.s(theme::CARD_DIAMETER),
        );
        let mut head = card;
        head.left += self.s(18);
        head.right -= self.s(140);
        head.top += self.s(9);
        head.bottom = head.top + self.s(26);
        self.write(d.hDC, title, head, 3, theme::INK);
        head.top += self.s(27);
        head.bottom += self.s(22);
        self.write(d.hDC, detail, head, 2, theme::MUTED);
        let pill = RECT {
            left: card.right - self.s(122),
            top: card.top + self.s(18),
            right: card.right - self.s(18),
            bottom: card.top + self.s(48),
        };
        let (fill, ink) = if on {
            (theme::TEAL, theme::PANEL)
        } else {
            (theme::PAPER, theme::MUTED)
        };
        theme::card(d.hDC, &pill, fill, fill, self.s(30));
        // SAFETY: atribut teks; font lama dikembalikan.
        unsafe {
            SetTextColor(d.hDC, ink);
            let old: HGDIOBJ = SelectObject(d.hDC, self.fonts[4].into());
            theme::text(d.hDC, &value, pill, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            SelectObject(d.hDC, old);
        }
    }

    /// Kepala, penunjuk langkah, dan teks layar yang aktif.
    fn paint(&self) {
        let mut paint = PAINTSTRUCT::default();
        // SAFETY: pasangan BeginPaint/EndPaint; objek GDI lokal dikembalikan dan dihapus.
        unsafe {
            let dc = BeginPaint(self.hwnd.get(), &mut paint);
            // Kepala bergradasi: dari NIGHT ke hijau yang lebih terang.
            const BANDS: i32 = 64;
            for band in 0..BANDS {
                let mix = |from: i32, to: i32| (from + (to - from) * band / (BANDS - 1)) as u8;
                let brush = CreateSolidBrush(theme::rgb(mix(12, 14), mix(42, 104), mix(37, 89)));
                let mut slice = self.rect(0, 0, 0, 84);
                slice.left = self.s(WIDTH) * band / BANDS;
                slice.right = self.s(WIDTH) * (band + 1) / BANDS;
                FillRect(dc, &slice, brush);
                let _ = DeleteObject(brush.into());
            }
            let size = self.s(40);
            if let Ok(icon) = LoadImageW(
                Some(instance()),
                PCWSTR(std::ptr::without_provenance(1)),
                IMAGE_ICON,
                size,
                size,
                LR_DEFAULTCOLOR,
            ) {
                let icon = HICON(icon.0);
                let _ = DrawIconEx(
                    dc,
                    self.s(32),
                    self.s(22),
                    icon,
                    size,
                    size,
                    0,
                    None,
                    DI_NORMAL,
                );
                let _ = windows::Win32::UI::WindowsAndMessaging::DestroyIcon(icon);
            }
            self.write(
                dc,
                PRODUCT_NAME,
                self.rect(84, 18, 600, 50),
                3,
                theme::PANEL,
            );
            self.write(
                dc,
                crate::lang::tr(
                    "Desktop HP Android di laptop Anda",
                    "Your Android phone's desktop on your laptop",
                ),
                self.rect(84, 46, 600, 68),
                2,
                theme::GLOW,
            );
            let view = self.view.get();
            let empty = self.rows.borrow().is_empty();
            let cable = self.usb_tab.get();
            let adb = self.usb.borrow().adb;
            let (title, subtitle) = match view {
                View::Phones => (
                    crate::lang::tr("Pilih HP Anda", "Choose your phone"),
                    if empty && cable {
                        crate::lang::tr("Belum ada HP di kabel.", "No phone on the cable yet.")
                    } else if empty {
                        crate::lang::tr("Belum ada HP yang ditemukan.", "No phone found yet.")
                    } else {
                        crate::lang::tr(
                            "Klik HP yang ingin dipakai, lalu tekan Sambungkan.",
                            "Click the phone you want, then press Connect.",
                        )
                    },
                ),
                View::Address => (
                    crate::lang::tr("Ketik alamat HP", "Enter phone address"),
                    crate::lang::tr(
                        "Alamat tertulis di Deskpal di HP, bagian bawah Beranda.",
                        "The address is shown in Deskpal on the phone, at the bottom of Home.",
                    ),
                ),
                View::Settings => (
                    crate::lang::tr("Pengaturan", "Settings"),
                    crate::lang::tr("Klik baris untuk mengubahnya.", "Click a row to change it."),
                ),
            };
            self.write(dc, title, self.rect(32, 150, 470, 184), 1, theme::INK);
            self.write(dc, subtitle, self.rect(32, 186, 608, 208), 2, theme::MUTED);
            let status = self.status.borrow().clone();
            if view != View::Settings {
                self.write(dc, &status, self.rect(32, 394, 608, 414), 2, theme::AMBER);
                self.write(
                    dc,
                    crate::lang::tr("Tampilkan di laptop", "Show on the laptop"),
                    self.rect(32, 418, 608, 438),
                    4,
                    theme::MUTED,
                );
            }
            if view == View::Phones && empty {
                let card = self.rect(32, 214, 608, 390);
                theme::card(
                    dc,
                    &card,
                    theme::PANEL,
                    theme::LINE,
                    self.s(theme::CARD_DIAMETER),
                );
                let steps: &[&str] = if !cable {
                    &[
                        crate::lang::tr(
                            "Buka Deskpal di HP sampai tertulis Siap disambungkan.",
                            "Open Deskpal on the phone until it says Ready to connect.",
                        ),
                        crate::lang::tr(
                            "Sambungkan HP dan laptop ke Wi-Fi yang sama.",
                            "Connect phone and laptop to the same Wi-Fi.",
                        ),
                        crate::lang::tr(
                            "Bila Windows bertanya soal firewall, pilih Izinkan.",
                            "If Windows asks about the firewall, choose Allow.",
                        ),
                        crate::lang::tr("Tekan Cari ulang.", "Press Search again."),
                    ]
                } else if adb {
                    &[
                        crate::lang::tr(
                            "Di HP: Opsi pengembang, nyalakan USB debugging.",
                            "On the phone: Developer options, turn on USB debugging.",
                        ),
                        crate::lang::tr(
                            "Colok HP ke laptop dengan kabel data.",
                            "Plug the phone into the laptop with a data cable.",
                        ),
                        crate::lang::tr(
                            "Di HP, tekan Izinkan pada dialog USB debugging.",
                            "On the phone, tap Allow in the USB debugging dialog.",
                        ),
                        crate::lang::tr(
                            "Biarkan Deskpal terbuka di HP.",
                            "Keep Deskpal open on the phone.",
                        ),
                    ]
                } else {
                    &[
                        crate::lang::tr(
                            "Mode USB memerlukan adb (Android Platform Tools) dari Google.",
                            "USB mode needs adb (Android Platform Tools) from Google.",
                        ),
                        crate::lang::tr(
                            "Pasang dengan tombol di bawah, setujui di jendela yang terbuka.",
                            "Install it with the button below and accept in the window.",
                        ),
                    ]
                };
                for (index, step) in steps.iter().enumerate() {
                    let top = 228 + index as i32 * 40;
                    let circle = self.rect(52, top, 78, top + 26);
                    theme::card(dc, &circle, theme::MINT, theme::MINT, self.s(26));
                    self.write(
                        dc,
                        &(index + 1).to_string(),
                        self.rect(61, top, 78, top + 26),
                        4,
                        theme::TEAL,
                    );
                    self.write(dc, step, self.rect(92, top, 600, top + 26), 0, theme::INK);
                }
            }
            if view == View::Address {
                let card = self.rect(32, 220, 608, 266);
                theme::card(dc, &card, theme::PANEL, theme::LINE, self.s(20));
                SetTextColor(dc, theme::MUTED);
                let old = SelectObject(dc, self.fonts[0].into());
                theme::text(
                    dc,
                    crate::lang::tr(
                        "Bila HP tidak muncul di daftar:\n\
                     •  HP dan laptop harus di Wi-Fi yang sama.\n\
                     •  Matikan VPN.\n\
                     •  Izinkan Deskpal di firewall Windows.",
                        "If the phone is not listed:\n1. Open Deskpal on the phone, Home tab.\n2. Open \"Laptop cannot find this phone?\".\n3. Type the address shown there.",
                    ),
                    self.rect(32, 276, 608, 358),
                    DT_WORDBREAK,
                );
                SelectObject(dc, old);
            }
            let known = self
                .selected
                .borrow()
                .as_ref()
                .is_some_and(|r| r.fingerprint.is_some());
            if view == View::Phones && !empty {
                let hint = if cable && !self.choice.borrow().pair {
                    crate::lang::tr(
                        "HP yang belum dikenal akan meminta mencocokkan kode 6 angka.",
                        "A phone that is not known yet asks you to compare a 6-digit code.",
                    )
                } else if self.choice.borrow().pair || !known {
                    crate::lang::tr(
                        "Anda akan diminta mencocokkan kode 6 angka di HP dan laptop.",
                        "You will be asked to compare a 6-digit code on the phone and laptop.",
                    )
                } else {
                    crate::lang::tr(
                        "HP ini sudah dikenal, tidak perlu kode lagi.",
                        "This phone is known; no code needed.",
                    )
                };
                self.write(dc, hint, self.rect(32, 574, 608, 596), 2, theme::MUTED);
            }
            let line = self.rect(32, 601, 608, 602);
            theme::card(dc, &line, theme::LINE, theme::LINE, 0);
            let _ = EndPaint(self.hwnd.get(), &paint);
        }
    }
}

/// Isi `picker.txt`: "<kabel 0/1> <bit mode>"; yang tidak dikenali = Wi-Fi, Desktop.
fn read_prefs(text: &str) -> (bool, u8) {
    let mut words = text.split_whitespace();
    let usb = words.next() == Some("1");
    let mode = match words.next().and_then(|w| w.parse().ok()) {
        Some(hello_flag::MIRROR) => hello_flag::MIRROR,
        _ => hello_flag::DESKTOP,
    };
    (usb, mode)
}

/// Alamat IPv4 atau nama host, tanpa port, spasi, atau jalur.
fn valid_host(host: &str) -> bool {
    !host.is_empty() && !host.contains([' ', '/', '\\', ':', '\t', '\r', '\n'])
}

unsafe extern "system" fn picker_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: pointer dipasang `show` dan dilepas sebelum Picker dihapus.
    let picker = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Picker).as_ref() };
    let Some(picker) = picker else {
        // SAFETY: penanganan default.
        return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    };
    match message {
        WM_PAINT => picker.paint(),
        SCAN_DONE => picker.scanned(),
        // HP yang dicolok muncul sendiri.
        WM_TIMER => {
            if picker.view.get() == View::Phones && picker.usb_tab.get() {
                picker.scan_for(false);
            }
        }
        WM_COMMAND => picker.command(wparam.0 & 0xFFFF, (wparam.0 >> 16) as u32),
        WM_DRAWITEM => {
            // SAFETY: lparam WM_DRAWITEM menunjuk DRAWITEMSTRUCT.
            picker.draw(unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) });
            return LRESULT(1);
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLORLISTBOX => {
            let dc = HDC(wparam.0 as *mut _);
            // SAFETY: dc dan jendela dari pesan.
            unsafe {
                // Kotak alamat duduk di kartu putih.
                if lparam.0 == picker.item(ADDRESS).0 as isize {
                    return DefWindowProcW(hwnd, message, wparam, lparam);
                }
                SetTextColor(dc, theme::INK);
                SetBkColor(dc, theme::PAPER);
            }
            return LRESULT(picker.background.0 as isize);
        }
        // SAFETY: jendela milik thread ini.
        WM_CLOSE => {
            let _ = unsafe { DestroyWindow(hwnd) };
        }
        // SAFETY: tanpa prasyarat.
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        // SAFETY: penanganan default.
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    LRESULT(0)
}

/// Menampilkan jendela sampai pengguna memilih HP (`true`) atau menutupnya (`false`).
pub(super) fn show(choice: &mut Choice, trust_path: std::path::PathBuf) -> Result<bool> {
    // SAFETY: tanpa prasyarat.
    let scale = unsafe { GetDpiForSystem() } as f32 / 96.0;
    let font = |pixels: i32, weight| theme::font((pixels as f32 * scale) as i32, weight);
    let prefs = std::fs::read_to_string(trust_path.with_file_name(PREFS_FILE)).unwrap_or_default();
    let (usb_tab, mode) = read_prefs(&prefs);
    let picker = Picker {
        hwnd: Cell::new(HWND::default()),
        scale,
        fonts: [
            font(16, 400),
            font(26, 600),
            font(14, 400),
            font(18, 600),
            font(13, 600),
        ],
        // SAFETY: tanpa prasyarat.
        background: unsafe { CreateSolidBrush(theme::PAPER) },
        choice: RefCell::new(Choice {
            pair: false,
            mode,
            ..choice.clone()
        }),
        accepted: Cell::new(false),
        rows: RefCell::default(),
        selected: RefCell::default(),
        scan: RefCell::default(),
        usb_tab: Cell::new(usb_tab),
        usb: RefCell::default(),
        found: RefCell::default(),
        trust_path,
        view: Cell::new(View::Phones),
        status: RefCell::default(),
    };
    // SAFETY: kelas dan jendela dibuat di thread ini; `picker` hidup sampai jendela hancur.
    unsafe {
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(picker_proc),
            hInstance: instance(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(Some(instance()), PCWSTR(std::ptr::without_provenance(1)))
                .unwrap_or_default(),
            hbrBackground: picker.background,
            lpszClassName: CLASS,
            ..Default::default()
        };
        // Kuas latar berganti tiap tampil, jadi kelas didaftarkan ulang.
        let _ = windows::Win32::UI::WindowsAndMessaging::UnregisterClassW(CLASS, Some(instance()));
        RegisterClassExW(&class);
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut frame = picker.rect(0, 0, WIDTH, HEIGHT);
        let _ = AdjustWindowRect(&mut frame, style, false);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            CLASS,
            &HSTRING::from(PRODUCT_NAME),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            frame.right - frame.left,
            frame.bottom - frame.top,
            None,
            None,
            Some(instance()),
            None,
        )
        .map_err(win("CreateWindowEx"))?;
        picker.hwnd.set(hwnd);
        theme::title_bar(hwnd);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, std::ptr::from_ref(&picker) as isize);
        picker.create();
        SetTimer(Some(hwnd), 1, USB_POLL_MS, None);
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = UpdateWindow(hwnd);
        let mut message = MSG::default();
        while IsWindow(Some(hwnd)).as_bool() && GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if !IsDialogMessageW(hwnd, &message).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    drain_quit();
    *choice = picker.choice.borrow().clone();
    Ok(picker.accepted.get())
}

#[cfg(test)]
mod tests {
    use link_security::TrustedPhone;

    use super::*;

    fn trust() -> TrustStore {
        let mut t = TrustStore::default();
        t.put(TrustedPhone {
            fingerprint_hex: "bbbbbbbbbbbbbbbbcccc".into(),
            name: "HP kerja".into(),
            last_host: "127.0.0.1".into(),
        });
        t
    }

    fn found(host: &str, fp: &str) -> DiscoveredPhone {
        DiscoveredPhone {
            name: "iklan".into(),
            host: host.into(),
            port: 47800,
            fp_prefix: fp.into(),
        }
    }

    #[test]
    fn found_trusted_phone_updates_its_saved_row() {
        let list = rows(&trust(), &[found("10.0.0.3", "bbbbbbbbbbbbbbbb")]);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].title, "HP kerja");
        assert_eq!(list[0].host, "10.0.0.3");
        assert!(list[0].detail.starts_with("Siap"));
        assert_eq!(list[0].fingerprint.as_deref(), Some("bbbbbbbbbbbbbbbbcccc"));
    }

    #[test]
    fn stranger_is_a_new_row_without_a_pin() {
        // Alamat sama dengan HP tersimpan tidak boleh menimpa barisnya.
        let list = rows(&trust(), &[found("127.0.0.1", "aaaaaaaaaaaaaaaa")]);
        assert_eq!(list.len(), 2);
        assert!(list[0].detail.starts_with("Pernah"));
        assert_eq!(list[1].fingerprint, None);
    }

    #[test]
    fn remembered_choices_fall_back_to_wifi_desktop() {
        assert_eq!(read_prefs(""), (false, hello_flag::DESKTOP));
        assert_eq!(read_prefs("1 8"), (true, hello_flag::MIRROR));
        assert_eq!(read_prefs("0 99"), (false, hello_flag::DESKTOP));
    }

    #[test]
    fn address_box_rejects_ports_and_paths() {
        for bad in ["", "1.2.3.4:47800", "a b", "http://x", "a\\b"] {
            assert!(!valid_host(bad), "{bad}");
        }
        assert!(valid_host("192.168.1.3"));
        assert!(valid_host("Android_1234.local"));
    }
}
