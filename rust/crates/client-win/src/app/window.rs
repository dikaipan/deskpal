//! Jendela utama: render frame terbaru, teruskan input, layar penuh, statistik.

use std::cell::{Cell, RefCell};
use std::fs::File;
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use link_proto::{Key, Message};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromWindow, PAINTSTRUCT, PtInRect, ScreenToClient,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetCapture, GetKeyState, MAPVK_VK_TO_CHAR, MapVirtualKeyW, ReleaseCapture,
    SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::Shell::HDROP;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CheckMenuItem, DefWindowProcW, DestroyWindow, GWL_STYLE, GetClientRect,
    GetCursorPos, GetForegroundWindow, GetMessageTime, GetSystemMenu, GetWindowLongW,
    GetWindowPlacement, GetWindowRect, HC_ACTION, HWND_TOP, HWND_TOPMOST, IsIconic,
    IsWindowVisible, IsZoomed, KBDLLHOOKSTRUCT, LLKHF_ALTDOWN, LLKHF_EXTENDED, LLKHF_UP,
    MB_ICONINFORMATION, MB_OK, MF_BYCOMMAND, MF_CHECKED, MF_UNCHECKED, MSG, MessageBoxW,
    PM_NOREMOVE, PeekMessageW, PostMessageW, PostQuitMessage, SC_MAXIMIZE, SW_HIDE, SW_MINIMIZE,
    SW_RESTORE, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
    SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowLongW, SetWindowPlacement, SetWindowPos,
    SetWindowTextW, ShowWindow, WINDOWPLACEMENT, WM_APP, WM_CAPTURECHANGED, WM_CHAR, WM_DEADCHAR,
    WM_DESTROY, WM_DROPFILES, WM_ERASEBKGND, WM_KEYDOWN, WM_KEYFIRST, WM_KEYLAST, WM_KEYUP,
    WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDBLCLK, WM_MBUTTONDOWN,
    WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_MOVE, WM_PAINT, WM_RBUTTONDBLCLK,
    WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SIZE, WM_SYSCHAR, WM_SYSCOMMAND, WM_SYSDEADCHAR,
    WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDBLCLK, WM_XBUTTONDOWN, WM_XBUTTONUP,
    WS_OVERLAPPEDWINDOW,
};
use windows::core::{HSTRING, w};

use super::chrome::{self, BAR_HEIGHT, BAR_WIDTH};
use super::share::Sharing;
use super::video::{STAGES, VideoState};
use crate::brand::PRODUCT_NAME;
use crate::input::{Action, Forwarder, KeyInput, Modifiers, button, keymap::vk};
use crate::link::{Event, LinkSender, now_us};
use crate::probe::LatencyProbe;
use crate::video::{DecodedFrame, Renderer};

pub(super) const CLIPBOARD_COMMAND: usize = 0x1100;
pub(super) const AUDIO_COMMAND: usize = 0x1110;
pub(super) const SESSION_INFO_COMMAND: usize = 0x1120;
/// `WM_MOUSELEAVE` (commctrl.h).
const WM_MOUSELEAVE: u32 = 0x02A3;
/// Dikirim hook keyboard: wParam = vk, lParam = `HOOK_UP` | `HOOK_EXTENDED`.
const WM_APP_HOOK_KEY: u32 = WM_APP + 20;
const HOOK_UP: isize = 1;
const HOOK_EXTENDED: isize = 2;

/// Jendela yang menerima tombol sistem selama grab aktif (0 = tidak ada).
static HOOK_WINDOW: AtomicIsize = AtomicIsize::new(0);
static HOOK_GRAB: AtomicBool = AtomicBool::new(true);

/// Hook tingkat rendah: Win, Alt+Tab, Alt+Esc, Alt+Space, Ctrl+Esc dikirim ke HP, bukan Windows.
pub(super) unsafe extern "system" fn keyboard_hook(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let target = HOOK_WINDOW.load(Ordering::Relaxed);
    if code == HC_ACTION as i32
        && target != 0
        && HOOK_GRAB.load(Ordering::Relaxed)
        // SAFETY: tanpa prasyarat.
        && unsafe { GetForegroundWindow() }.0 as isize == target
    {
        // SAFETY: untuk WH_KEYBOARD_LL, lParam menunjuk KBDLLHOOKSTRUCT.
        let k = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let alt = k.flags.0 & LLKHF_ALTDOWN.0 != 0;
        // SAFETY: tanpa prasyarat.
        let ctrl = unsafe { GetAsyncKeyState(vk::CONTROL as i32) } < 0;
        let system = matches!(k.vkCode, vk::LWIN | vk::RWIN)
            || (alt && matches!(k.vkCode, vk::TAB | vk::ESCAPE | vk::SPACE))
            || (ctrl && k.vkCode == vk::ESCAPE);
        if system {
            let mut flags = 0;
            if k.flags.0 & LLKHF_UP.0 != 0 {
                flags |= HOOK_UP;
            }
            if k.flags.0 & LLKHF_EXTENDED.0 != 0 {
                flags |= HOOK_EXTENDED;
            }
            // SAFETY: jendela tujuan milik thread yang menjalankan hook ini.
            let _ = unsafe {
                PostMessageW(
                    Some(HWND(target as *mut _)),
                    WM_APP_HOOK_KEY,
                    WPARAM(k.vkCode as usize),
                    LPARAM(flags),
                )
            };
            return LRESULT(1); // ditelan: Windows tidak melihatnya
        }
    }
    // SAFETY: diteruskan apa adanya.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn key_down(key: u32) -> bool {
    // SAFETY: tanpa prasyarat.
    unsafe { GetKeyState(key as i32) < 0 }
}

fn toggled(key: i32) -> bool {
    // SAFETY: tanpa prasyarat.
    unsafe { GetKeyState(key) & 1 != 0 }
}

fn modifiers() -> Modifiers {
    Modifiers {
        left_shift: key_down(vk::LSHIFT),
        right_shift: key_down(vk::RSHIFT),
        left_ctrl: key_down(vk::LCONTROL),
        left_alt: key_down(vk::LMENU),
        right_alt: key_down(vk::RMENU),
        caps_lock: toggled(0x14),
        num_lock: toggled(0x90),
    }
}

/// Windows mengirim AltGr sebagai Ctrl kiri yang langsung diikuti Right Alt ber-cap waktu sama.
fn next_is_altgr(hwnd: HWND) -> bool {
    let mut next = MSG::default();
    // SAFETY: hanya mengintip antrean thread ini.
    unsafe {
        PeekMessageW(&mut next, Some(hwnd), WM_KEYFIRST, WM_KEYLAST, PM_NOREMOVE).as_bool()
            && (next.message == WM_KEYDOWN || next.message == WM_SYSKEYDOWN)
            && next.wParam.0 == vk::MENU as usize
            && next.lParam.0 & (1 << 24) != 0
            && next.time == GetMessageTime() as u32
    }
}

fn point_of(lparam: LPARAM) -> (i32, i32) {
    let v = lparam.0 as u32;
    (
        i32::from(v as u16 as i16),
        i32::from((v >> 16) as u16 as i16),
    )
}

fn client_size(hwnd: HWND) -> (i32, i32) {
    let mut rc = RECT::default();
    // SAFETY: rc valid.
    let _ = unsafe { GetClientRect(hwnd, &mut rc) };
    (rc.right, rc.bottom)
}

pub(super) struct App {
    pub hwnd: Cell<HWND>,
    pub nav: Cell<HWND>,
    bar: Cell<HWND>,
    input: RefCell<Forwarder>,
    sender: LinkSender,
    renderer: RefCell<Renderer>,
    current: RefCell<Option<DecodedFrame>>,
    video: Arc<VideoState>,
    probe: Option<Arc<LatencyProbe>>,
    phone_name: String,
    video_size: Cell<(u32, u32)>,
    /// Jendela sedang berbentuk tegak; `wide_rect` = posisinya sebelum itu.
    tall: Cell<bool>,
    wide_rect: Cell<RECT>,
    pub sharing: RefCell<Sharing>,
    title: RefCell<String>,
    overlay_on: Cell<bool>,
    overlay: RefCell<String>,
    /// Petunjuk singkat di atas gambar, sampai waktu ini.
    hint_until_us: Cell<i64>,
    fullscreen: Cell<bool>,
    placement: Cell<WINDOWPLACEMENT>,
    bar_hover_since_us: Cell<i64>,
    tracking_leave: Cell<bool>,
    presented: Cell<u32>,
    pub total_frames: Cell<u64>,
    pub start_us: Cell<i64>,
    last_stats_us: Cell<i64>,
    stats_file: RefCell<Option<File>>,
}

pub(super) struct AppParts {
    pub hwnd: HWND,
    pub sender: LinkSender,
    pub renderer: Renderer,
    pub video: Arc<VideoState>,
    pub probe: Option<Arc<LatencyProbe>>,
    pub phone_name: String,
    pub video_size: (u32, u32),
    pub sharing: Sharing,
    pub stats_file: Option<File>,
}

impl App {
    pub fn new(p: AppParts) -> Self {
        HOOK_WINDOW.store(p.hwnd.0 as isize, Ordering::Relaxed);
        HOOK_GRAB.store(true, Ordering::Relaxed);
        Self {
            hwnd: Cell::new(p.hwnd),
            nav: Cell::new(HWND::default()),
            bar: Cell::new(HWND::default()),
            input: RefCell::new(Forwarder::new(p.video_size)),
            sender: p.sender,
            renderer: RefCell::new(p.renderer),
            current: RefCell::new(None),
            video: p.video,
            probe: p.probe,
            phone_name: p.phone_name,
            video_size: Cell::new(p.video_size),
            tall: Cell::new(false),
            wide_rect: Cell::new(RECT::default()),
            sharing: RefCell::new(p.sharing),
            title: RefCell::new(String::new()),
            overlay_on: Cell::new(false),
            overlay: RefCell::new(String::new()),
            hint_until_us: Cell::new(0),
            fullscreen: Cell::new(false),
            placement: Cell::new(WINDOWPLACEMENT::default()),
            bar_hover_since_us: Cell::new(0),
            tracking_leave: Cell::new(false),
            presented: Cell::new(0),
            total_frames: Cell::new(0),
            start_us: Cell::new(now_us()),
            last_stats_us: Cell::new(now_us()),
            stats_file: RefCell::new(p.stats_file),
        }
    }

    pub fn update_title(&self) {
        let keyboard = if self.input.borrow().grabbed() {
            crate::lang::tr("Keyboard ke HP", "Keyboard to phone")
        } else {
            crate::lang::tr("Keyboard ke Windows", "Keyboard to Windows")
        };
        let mut title = format!("{PRODUCT_NAME} — {}  ·  {keyboard}", self.phone_name);
        if let Ok(sharing) = self.sharing.try_borrow() {
            for part in sharing.status() {
                title.push_str("  ·  ");
                title.push_str(&part);
            }
        }
        if *self.title.borrow() == title {
            return;
        }
        // SAFETY: jendela milik thread ini.
        let _ = unsafe { SetWindowTextW(self.hwnd.get(), &HSTRING::from(title.as_str())) };
        *self.title.borrow_mut() = title;
    }

    fn run_actions(&self, actions: Vec<Action>) {
        let hwnd = self.hwnd.get();
        for action in actions {
            match action {
                Action::Send(message) => self.sender.send(&message),
                Action::ToggleFullscreen => self.toggle_fullscreen(),
                Action::ToggleOverlay => {
                    self.overlay_on.set(!self.overlay_on.get());
                    self.render(true);
                }
                Action::GrabChanged(on) => {
                    HOOK_GRAB.store(on, Ordering::Relaxed);
                    println!("grab keyboard {}", if on { "aktif" } else { "lepas" });
                    self.update_title();
                }
                // SAFETY: jendela milik thread ini. ReleaseCapture memicu WM_CAPTURECHANGED
                // secara sinkron; saat itu tidak ada borrow yang dipegang.
                Action::Capture(true) => unsafe {
                    SetCapture(hwnd);
                },
                Action::Capture(false) => unsafe {
                    if GetCapture() == hwnd {
                        let _ = ReleaseCapture();
                    }
                },
            }
        }
    }

    /// Menjalankan satu langkah penerus input, lalu aksinya sesudah borrow dilepas.
    fn input(&self, step: impl FnOnce(&mut Forwarder, &mut Vec<Action>)) {
        let mut actions = Vec::new();
        step(&mut self.input.borrow_mut(), &mut actions);
        self.run_actions(actions);
    }

    fn on_key(&self, k: KeyInput) {
        let mods = modifiers();
        self.input(|f, out| f.key(&k, &mods, out));
    }

    fn mouse_button(&self, which: u8, down: bool, lparam: LPARAM) {
        let (size, point, mods) = (client_size(self.hwnd.get()), point_of(lparam), modifiers());
        self.input(|f, out| f.mouse_button(which, down, size, point, &mods, out));
    }

    fn wheel(&self, wparam: WPARAM, lparam: LPARAM, horizontal: bool) {
        let (x, y) = point_of(lparam); // koordinat layar untuk pesan roda
        let mut point = POINT { x, y };
        // SAFETY: jendela milik thread ini.
        let _ = unsafe { ScreenToClient(self.hwnd.get(), &mut point) };
        // Satu klik roda = 120; touchpad mengirim langkah lebih kecil (gulir halus).
        let notches = f32::from((wparam.0 >> 16) as u16 as i16) / 120.0;
        let (size, mods) = (client_size(self.hwnd.get()), modifiers());
        self.input(|f, out| f.wheel(notches, horizontal, size, (point.x, point.y), &mods, out));
    }

    pub fn press_back(&self) {
        for action in [0, 1] {
            self.sender.send(&Message::Key(Key {
                action,
                repeat: 0,
                keycode: 4, // KEYCODE_BACK
                meta: 0,
            }));
        }
    }

    /// Memutar jendela terdepan di desktop HP: dikirim sebagai Win+R, ditangani HP.
    pub fn rotate_window(&self) {
        for action in [0, 1] {
            self.sender.send(&Message::Key(Key {
                action,
                repeat: 0,
                keycode: 46,   // KEYCODE_R
                meta: 0x30000, // META_META_ON | META_META_LEFT_ON
            }));
        }
    }

    pub fn show_desktop(&self, open_start: bool) {
        self.sender.send(&Message::ShowDesktop { open_start });
    }

    pub fn hide(&self, hwnd: HWND) {
        // SAFETY: jendela milik thread ini.
        let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
    }

    pub fn minimize(&self) {
        // SAFETY: jendela milik thread ini.
        let _ = unsafe { ShowWindow(self.hwnd.get(), SW_MINIMIZE) };
    }

    pub fn close(&self) {
        let hwnd = self.hwnd.get();
        if !hwnd.is_invalid() {
            // SAFETY: jendela milik thread ini.
            let _ = unsafe { DestroyWindow(hwnd) };
        }
    }

    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen.get()
    }

    /// Layar penuh tanpa bingkai di monitor tempat jendela berada (PLAN §5.7).
    pub fn toggle_fullscreen(&self) {
        let hwnd = self.hwnd.get();
        // SAFETY: jendela milik thread ini; struktur keluaran valid.
        unsafe {
            let style = GetWindowLongW(hwnd, GWL_STYLE);
            let overlapped = WS_OVERLAPPEDWINDOW.0 as i32;
            if !self.fullscreen.get() {
                let mut placement = WINDOWPLACEMENT {
                    length: size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                let mut info = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                if GetWindowPlacement(hwnd, &mut placement).is_err()
                    || !GetMonitorInfoW(monitor, &mut info).as_bool()
                {
                    return;
                }
                self.placement.set(placement);
                SetWindowLongW(hwnd, GWL_STYLE, style & !overlapped);
                self.fullscreen.set(true);
                self.hint_until_us.set(now_us() + 5_000_000);
                let m = info.rcMonitor;
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOP),
                    m.left,
                    m.top,
                    m.right - m.left - chrome::navigation_reserve(hwnd),
                    m.bottom - m.top,
                    SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                );
                self.render(true);
            } else {
                SetWindowLongW(hwnd, GWL_STYLE, style | overlapped);
                self.fullscreen.set(false);
                self.hint_until_us.set(0);
                let _ = SetWindowPlacement(hwnd, &self.placement.get());
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                );
            }
        }
    }

    /// Menampilkan frame terbaru. `force` = gambar ulang walau tidak ada frame baru.
    pub fn render(&self, mut force: bool) {
        let Ok(mut current) = self.current.try_borrow_mut() else {
            return;
        };
        if let Some(frame) = self.video.take_frame() {
            self.follow_video_size((frame.width, frame.height));
            *current = Some(frame);
            force = true;
            self.presented.set(self.presented.get() + 1);
            self.total_frames.set(self.total_frames.get() + 1);
        }
        if !force {
            return;
        }
        let mut text = if self.overlay_on.get() {
            self.overlay.borrow().clone()
        } else {
            String::new()
        };
        if self.hint_until_us.get() > now_us() {
            let hint = crate::lang::tr(
                "Layar penuh.  Kembali ke mode jendela: Ctrl kanan + F,\n\
                        atau arahkan mouse ke tepi atas layar lalu pilih \"Mode jendela\".",
                "Full screen.  Back to window mode: Right Ctrl + F,\nor move the mouse to the top edge and choose \"Window mode\".",
            );
            text = if text.is_empty() {
                hint.to_owned()
            } else {
                format!("{hint}\n\n{text}")
            };
        }
        if let Ok(mut renderer) = self.renderer.try_borrow_mut() {
            renderer.present(current.as_ref(), &text);
        }
    }

    /// HP memutar desktop: koordinat mouse dan bentuk jendela mengikuti ukuran video.
    fn follow_video_size(&self, size: (u32, u32)) {
        if size.0 == 0 || size.1 == 0 {
            return;
        }
        if size != self.video_size.get() {
            self.video_size.set(size);
            if let Ok(mut input) = self.input.try_borrow_mut() {
                input.set_video(size);
            }
        }
        let tall = size.1 > size.0;
        if tall != self.tall.get() && !self.fullscreen.get() {
            self.tall.set(tall);
            self.shape_window(size);
        }
    }

    /// Tegak: setinggi area kerja monitor dengan rasio video. Melebar: kembali seperti semula.
    fn shape_window(&self, (video_w, video_h): (u32, u32)) {
        let hwnd = self.hwnd.get();
        // SAFETY: jendela milik thread ini; semua struktur keluaran lokal dan berukuran benar.
        unsafe {
            if IsZoomed(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let mut now = RECT::default();
            let mut client = RECT::default();
            let _ = GetWindowRect(hwnd, &mut now);
            let _ = GetClientRect(hwnd, &mut client);
            let rect = if self.tall.get() {
                self.wide_rect.set(now);
                let mut info = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let _ =
                    GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info);
                let work = info.rcWork;
                let frame_w = (now.right - now.left) - client.right;
                let frame_h = (now.bottom - now.top) - client.bottom;
                let height = work.bottom - work.top;
                let width = ((height - frame_h) as i64 * i64::from(video_w) / i64::from(video_h))
                    as i32
                    + frame_w;
                let left = ((now.left + now.right - width) / 2)
                    .clamp(work.left, (work.right - width).max(work.left));
                RECT {
                    left,
                    top: work.top,
                    right: left + width,
                    bottom: work.top + height,
                }
            } else {
                self.wide_rect.get()
            };
            if rect.right > rect.left {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
    }

    /// Pekerjaan berkala dari loop pesan (tiap putaran, paling lama 100 ms).
    pub fn tick(&self) {
        let now = now_us();
        if now - self.last_stats_us.get() >= 1_000_000 {
            self.update_stats(now);
        }
        self.update_fullscreen_bar(now);
        self.update_navigation_bar();
        self.update_sharing();
        let hint = self.hint_until_us.get();
        if hint != 0 && now > hint {
            self.hint_until_us.set(0);
            self.render(true);
        }
    }

    fn update_sharing(&self) {
        let events = self.video.take_side_events();
        if let Ok(mut sharing) = self.sharing.try_borrow_mut() {
            for event in events {
                match event {
                    Event::ClipboardState { active, message } => {
                        sharing.on_clipboard_state(active, &message);
                    }
                    Event::ClipboardText(text) => sharing.on_clipboard_text(text),
                    _ => {}
                }
            }
            sharing.tick();
        }
        if !self.hwnd.get().is_invalid() {
            self.update_title();
        }
    }

    fn check_menu(&self, command: usize, on: bool) {
        let state = if on { MF_CHECKED } else { MF_UNCHECKED };
        // SAFETY: menu sistem jendela milik thread ini.
        unsafe {
            CheckMenuItem(
                GetSystemMenu(self.hwnd.get(), false),
                command as u32,
                (MF_BYCOMMAND | state).0,
            )
        };
    }

    fn update_navigation_bar(&self) {
        let (hwnd, nav) = (self.hwnd.get(), self.nav.get());
        if hwnd.is_invalid() || nav.is_invalid() {
            return;
        }
        // SAFETY: jendela milik thread ini.
        unsafe {
            let front = GetForegroundWindow();
            let show = !IsIconic(hwnd).as_bool() && (front == hwnd || front == nav);
            let visible = IsWindowVisible(nav).as_bool();
            if show && !visible {
                chrome::layout_navigation_bar(hwnd, nav);
                let _ = ShowWindow(nav, SW_SHOWNOACTIVATE);
            } else if !show && visible {
                let _ = ShowWindow(nav, SW_HIDE);
            }
        }
    }

    /// Bilah di tepi atas saat layar penuh: selalu ada jalan kembali.
    fn update_fullscreen_bar(&self, now: i64) {
        let hwnd = self.hwnd.get();
        if hwnd.is_invalid() {
            return;
        }
        // SAFETY: jendela milik thread ini; struktur keluaran valid.
        unsafe {
            let front = GetForegroundWindow();
            let mut bar = self.bar.get();
            if !self.fullscreen.get() || (front != hwnd && front != bar) {
                if !bar.is_invalid() && IsWindowVisible(bar).as_bool() {
                    let _ = ShowWindow(bar, SW_HIDE);
                }
                return;
            }
            if bar.is_invalid() {
                let Ok(created) = chrome::create_fullscreen_bar(hwnd) else {
                    return;
                };
                super::set_app(created, self);
                self.bar.set(created);
                bar = created;
            }
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info);
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let m = info.rcMonitor;
            let x = (m.left + m.right - BAR_WIDTH) / 2;
            let at_edge = p.y <= m.top + 1 && p.x >= x && p.x < x + BAR_WIDTH;
            let rect = RECT {
                left: x,
                top: m.top,
                right: x + BAR_WIDTH,
                bottom: m.top + BAR_HEIGHT,
            };
            if !IsWindowVisible(bar).as_bool() {
                // Muncul setelah pointer diam sebentar di tepi atas.
                if !at_edge {
                    self.bar_hover_since_us.set(0);
                } else if self.bar_hover_since_us.get() == 0 {
                    self.bar_hover_since_us.set(now);
                } else if now - self.bar_hover_since_us.get() > 250_000 {
                    let _ = SetWindowPos(
                        bar,
                        Some(HWND_TOPMOST),
                        x,
                        m.top,
                        BAR_WIDTH,
                        BAR_HEIGHT,
                        SWP_SHOWWINDOW | SWP_NOACTIVATE,
                    );
                }
            } else if !PtInRect(&rect, p).as_bool() && p.y > m.top + BAR_HEIGHT + 40 {
                let _ = ShowWindow(bar, SW_HIDE);
                self.bar_hover_since_us.set(0);
            }
        }
    }

    fn update_stats(&self, now: i64) {
        let dt = (now - self.last_stats_us.replace(now)) as f64 / 1e6;
        let s = &self.video.stats;
        let packets = s.packets.swap(0, Ordering::Relaxed);
        let bytes = s.bytes.swap(0, Ordering::Relaxed);
        let decoded = s.decoded.swap(0, Ordering::Relaxed);
        let decode_sum = s.decode_us_sum.swap(0, Ordering::Relaxed);
        let age_sum = s.age_us_sum.swap(0, Ordering::Relaxed);
        let age_max = s.age_us_max.swap(0, Ordering::Relaxed) as f64 / 1000.0;
        let presented = self.presented.replace(0);
        let per_frame = |sum: i64| {
            if decoded == 0 {
                0.0
            } else {
                sum as f64 / 1000.0 / f64::from(decoded)
            }
        };
        let (recv, decode_fps, shown) = (
            f64::from(packets) / dt,
            f64::from(decoded) / dt,
            f64::from(presented) / dt,
        );
        let mbps = bytes as f64 * 8.0 / 1e6 / dt;
        let (decode_ms, age_ms) = (per_frame(decode_sum), per_frame(age_sum));
        let rtt_ms = self.sender.rtt_us() as f64 / 1000.0;
        let encoded = s.host_encoded.load(Ordering::Relaxed);
        let dropped = s.host_dropped.load(Ordering::Relaxed);

        let mut text = format!(
            "{PRODUCT_NAME}  {}x{}\n\
             terima {recv:.0} fps  decode {decode_fps:.0} fps  tampil {shown:.0} fps\n\
             bitrate {mbps:.1} Mbps  RTT {rtt_ms:.1} ms  decode {decode_ms:.1} ms\n\
             umur frame (tangkap->decode) avg {age_ms:.0} ms  max {age_max:.0} ms\n\
             HP: encode {encoded} fps  drop {dropped}",
            self.video_size.get().0,
            self.video_size.get().1,
        );
        if let Some(probe) = &self.probe {
            text.push('\n');
            text.push_str(&probe.status());
        }
        *self.overlay.borrow_mut() = text;
        self.render(self.overlay_on.get());

        let stuck = now - self.video.stage_since_us.load(Ordering::Relaxed);
        let stage = usize::from(self.video.stage.load(Ordering::Relaxed));
        if stuck > 1_000_000 && stage != 0 {
            println!(
                "watchdog: thread video {} selama {:.1} s",
                STAGES[stage.min(STAGES.len() - 1)],
                stuck as f64 / 1e6
            );
        }
        let t = (now - self.start_us.get()) as f64 / 1e6;
        if let Some(file) = self.stats_file.borrow_mut().as_mut() {
            let _ = writeln!(
                file,
                "{t:.1},{recv:.1},{decode_fps:.1},{shown:.1},{mbps:.2},{rtt_ms:.2},{decode_ms:.2},\
                 {age_ms:.1},{age_max:.1},{encoded},{dropped}"
            );
        }
        if (t as i64) % 5 == 0 {
            println!(
                "t={t:.0}s terima {recv:.0} fps, decode {decode_fps:.0} fps, {mbps:.1} Mbps, \
                 RTT {rtt_ms:.1} ms, umur {age_ms:.0} ms (max {age_max:.0})"
            );
        }
    }

    fn show_info(&self) {
        let mut text = String::from(crate::lang::tr(
            "Ctrl kanan: alihkan keyboard HP / Windows\n\
             Ctrl kanan + F: layar penuh\n\
             Ctrl kanan + I: statistik",
            "Right Ctrl: switch keyboard between phone / Windows\n\
             Right Ctrl + F: full screen\n\
             Right Ctrl + I: statistics",
        ));
        let details = self.sharing.borrow().details();
        if !details.is_empty() {
            text.push_str("\n\n");
            text.push_str(&details);
        }
        // SAFETY: owner jendela milik thread ini; tidak ada borrow yang dipegang.
        unsafe {
            MessageBoxW(
                Some(self.hwnd.get()),
                &HSTRING::from(text),
                &HSTRING::from(PRODUCT_NAME),
                MB_OK | MB_ICONINFORMATION,
            )
        };
    }

    pub fn handle(&self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let hwnd = self.hwnd.get();
        // SAFETY (untuk semua DefWindowProcW di bawah): pesan diteruskan apa adanya.
        let default = || unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        match msg {
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
                let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
                let key = wparam.0 as u32;
                // Tanpa grab, Alt+F4 tetap menutup jendela.
                if !self.input.borrow().grabbed() && down && key == vk::F4 && key_down(vk::MENU) {
                    return default();
                }
                let bits = lparam.0 as u32;
                self.on_key(KeyInput {
                    vk: key,
                    down,
                    extended: bits & (1 << 24) != 0,
                    auto_repeat: down && bits & (1 << 30) != 0,
                    scan_code: (bits >> 16) & 0xFF,
                    // SAFETY: tanpa prasyarat.
                    produces_char: unsafe { MapVirtualKeyW(key, MAPVK_VK_TO_CHAR) } != 0,
                    next_is_altgr: key == vk::CONTROL && down && next_is_altgr(hwnd),
                });
                LRESULT(0)
            }
            WM_APP_HOOK_KEY => {
                let key = wparam.0 as u32;
                self.on_key(KeyInput {
                    vk: key,
                    down: lparam.0 & HOOK_UP == 0,
                    extended: lparam.0 & HOOK_EXTENDED != 0,
                    // SAFETY: tanpa prasyarat.
                    produces_char: unsafe { MapVirtualKeyW(key, MAPVK_VK_TO_CHAR) } != 0,
                    ..Default::default()
                });
                LRESULT(0)
            }
            WM_CHAR => {
                self.input(|f, out| f.char(wparam.0 as u16, out));
                LRESULT(0)
            }
            // Alt+huruf sudah dikirim sebagai tombol; telan bunyi menu.
            WM_SYSCHAR | WM_DEADCHAR | WM_SYSDEADCHAR => LRESULT(0),
            WM_MOUSEMOVE => {
                if !self.tracking_leave.get() {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    // SAFETY: struktur valid.
                    self.tracking_leave
                        .set(unsafe { TrackMouseEvent(&mut track) }.is_ok());
                }
                let (size, point, mods) = (client_size(hwnd), point_of(lparam), modifiers());
                self.input(|f, out| f.mouse_move(size, point, &mods, out));
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                self.tracking_leave.set(false);
                let mods = modifiers();
                self.input(|f, out| f.leave(&mods, out));
                LRESULT(0)
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.mouse_button(button::LEFT, true, lparam);
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                self.mouse_button(button::LEFT, false, lparam);
                LRESULT(0)
            }
            WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => {
                self.mouse_button(button::RIGHT, true, lparam);
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                self.mouse_button(button::RIGHT, false, lparam);
                LRESULT(0)
            }
            WM_MBUTTONDOWN | WM_MBUTTONDBLCLK => {
                self.mouse_button(button::MIDDLE, true, lparam);
                LRESULT(0)
            }
            WM_MBUTTONUP => {
                self.mouse_button(button::MIDDLE, false, lparam);
                LRESULT(0)
            }
            WM_XBUTTONDOWN | WM_XBUTTONDBLCLK | WM_XBUTTONUP => {
                let which = if (wparam.0 >> 16) & 0xFFFF == 1 {
                    button::BACK
                } else {
                    button::FORWARD
                };
                self.mouse_button(which, msg != WM_XBUTTONUP, lparam);
                LRESULT(1)
            }
            WM_MOUSEWHEEL => {
                self.wheel(wparam, lparam, false);
                LRESULT(0)
            }
            WM_MOUSEHWHEEL => {
                self.wheel(wparam, lparam, true);
                LRESULT(1)
            }
            WM_CAPTURECHANGED => {
                if lparam.0 != hwnd.0 as isize {
                    // try_borrow: ReleaseCapture kita sendiri memanggil ini secara sinkron.
                    if self.input.try_borrow().is_ok_and(|f| f.buttons() != 0) {
                        self.input(|f, out| f.release_all(out));
                    }
                }
                default()
            }
            WM_KILLFOCUS => {
                self.input(|f, out| f.focus_lost(out));
                default()
            }
            WM_MOVE => {
                chrome::layout_navigation_bar(hwnd, self.nav.get());
                LRESULT(0)
            }
            WM_SIZE => {
                let v = lparam.0 as u32;
                if let Ok(mut renderer) = self.renderer.try_borrow_mut()
                    && let Err(e) = renderer.resize(v & 0xFFFF, v >> 16)
                {
                    println!("ubah ukuran gagal: {e}");
                }
                self.render(true);
                chrome::layout_navigation_bar(hwnd, self.nav.get());
                LRESULT(0)
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                // SAFETY: pasangan BeginPaint/EndPaint pada jendela ini.
                unsafe {
                    BeginPaint(hwnd, &mut paint);
                    let _ = EndPaint(hwnd, &paint);
                }
                self.render(true);
                LRESULT(0)
            }
            WM_DROPFILES => {
                if let Ok(mut sharing) = self.sharing.try_borrow_mut() {
                    sharing.drop_files(HDROP(wparam.0 as *mut _));
                }
                LRESULT(0)
            }
            WM_SYSCOMMAND => {
                if wparam.0 & 0xFFF0 == SESSION_INFO_COMMAND {
                    self.show_info();
                    return LRESULT(0);
                }
                if wparam.0 & 0xFFF0 == AUDIO_COMMAND {
                    let on = self.sharing.borrow_mut().toggle_audio();
                    self.check_menu(AUDIO_COMMAND, on);
                    self.update_title();
                    return LRESULT(0);
                }
                if wparam.0 & 0xFFF0 == CLIPBOARD_COMMAND {
                    let on = self.sharing.borrow_mut().toggle_clipboard();
                    self.check_menu(CLIPBOARD_COMMAND, on);
                    self.update_title();
                    return LRESULT(0);
                }
                // Tombol maksimalkan (dan klik ganda judul) berarti layar penuh tanpa bingkai.
                if wparam.0 & 0xFFF0 == SC_MAXIMIZE as usize && !self.fullscreen.get() {
                    self.toggle_fullscreen();
                    return LRESULT(0);
                }
                default()
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_DESTROY => {
                HOOK_WINDOW.store(0, Ordering::Relaxed);
                self.hwnd.set(HWND::default());
                self.nav.set(HWND::default());
                self.bar.set(HWND::default());
                // SAFETY: mengakhiri loop pesan thread ini.
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            _ => default(),
        }
    }
}

pub(super) fn info_menu_label() -> windows::core::PCWSTR {
    if crate::lang::english() {
        w!("Control info")
    } else {
        w!("Info kontrol")
    }
}
