//! Mouse dan keyboard jendela -> pesan MOUSE / KEY / TEXT, plus grab keyboard (ADR-007).
//! Perilaku sama dengan `InputForwarder.cpp`.
//!
//! Tombol yang menghasilkan karakter dikirim sebagai TEXT (sesudah layout/IME Windows); tombol
//! tanpa karakter, semua tombol bersama Ctrl/Alt/Win, dan tombol modifier dikirim sebagai KEY.
//! Ctrl kanan adalah "host key": diketuk sendirian = alihkan grab, tidak pernah dikirim ke HP.
//!
//! Tidak memanggil Win32: keadaan keyboard diberikan pemanggil, hasilnya daftar [`Action`].

use std::collections::BTreeMap;

use link_proto::{Key, Message, Mouse};

use super::Letterbox;
use super::keymap::{android_keycode, meta, vk};

/// Nilai tombol mouse (sama dengan `BUTTON_*` Android).
pub mod button {
    pub const LEFT: u8 = 1;
    pub const RIGHT: u8 = 2;
    pub const MIDDLE: u8 = 4;
    pub const BACK: u8 = 8;
    pub const FORWARD: u8 = 16;
}

const MOVE: u8 = 0;
const DOWN: u8 = 1;
const UP: u8 = 2;
const SCROLL: u8 = 3;
const LEAVE: u8 = 4;

/// Keadaan tombol saat peristiwa terjadi (`GetKeyState`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Modifiers {
    pub left_shift: bool,
    pub right_shift: bool,
    pub left_ctrl: bool,
    pub left_alt: bool,
    pub right_alt: bool,
    pub caps_lock: bool,
    pub num_lock: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct KeyInput {
    pub vk: u32,
    pub down: bool,
    /// Bit 24 lParam.
    pub extended: bool,
    pub auto_repeat: bool,
    pub scan_code: u32,
    /// `MapVirtualKey(vk, MAPVK_VK_TO_CHAR) != 0`.
    pub produces_char: bool,
    /// Pesan berikutnya adalah Right Alt dengan cap waktu sama: Ctrl kiri ini palsu (AltGr).
    pub next_is_altgr: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Send(Message),
    ToggleFullscreen,
    ToggleOverlay,
    GrabChanged(bool),
    /// `true` = tangkap mouse (drag keluar jendela), `false` = lepaskan.
    Capture(bool),
}

#[derive(Debug, Clone, Copy)]
struct Held {
    code: u32,
    repeat: u16,
}

#[derive(Debug)]
pub struct Forwarder {
    video: (u32, u32),
    grab: bool,
    host_key_down: bool,
    host_key_used: bool,
    /// Win ditelan hook sehingga `GetKeyState` tidak melihatnya.
    win_down: bool,
    altgr_ctrl: bool,
    keys_down: BTreeMap<u32, Held>,
    high_surrogate: u16,
    buttons: u8,
    last: (u16, u16),
    pointer_inside: bool,
}

impl Forwarder {
    /// Ukuran video berubah (desktop HP diputar): koordinat mouse ikut.
    pub fn set_video(&mut self, video: (u32, u32)) {
        self.video = video;
    }

    pub fn new(video: (u32, u32)) -> Self {
        Self {
            video,
            grab: true,
            host_key_down: false,
            host_key_used: false,
            win_down: false,
            altgr_ctrl: false,
            keys_down: BTreeMap::new(),
            high_surrogate: 0,
            buttons: 0,
            last: (0, 0),
            pointer_inside: false,
        }
    }

    pub fn grabbed(&self) -> bool {
        self.grab
    }

    pub fn buttons(&self) -> u8 {
        self.buttons
    }

    fn meta_state(&self, m: &Modifiers) -> u32 {
        let altgr = m.right_alt && m.left_ctrl;
        let mut state = 0;
        let mut set = |on: bool, bits: u32| {
            if on {
                state |= bits;
            }
        };
        set(m.left_shift, meta::SHIFT_ON | meta::SHIFT_LEFT_ON);
        set(m.right_shift, meta::SHIFT_ON | meta::SHIFT_RIGHT_ON);
        set(m.left_ctrl && !altgr, meta::CTRL_ON | meta::CTRL_LEFT_ON);
        set(m.left_alt, meta::ALT_ON | meta::ALT_LEFT_ON);
        set(m.right_alt && !altgr, meta::ALT_ON | meta::ALT_RIGHT_ON);
        set(self.win_down, meta::META_ON | meta::META_LEFT_ON);
        set(m.caps_lock, meta::CAPS_LOCK_ON);
        set(m.num_lock, meta::NUM_LOCK_ON);
        state
    }

    pub fn key(&mut self, k: &KeyInput, mods: &Modifiers, out: &mut Vec<Action>) {
        let mut key = k.vk;
        // Host key: Ctrl kanan.
        if key == vk::CONTROL && k.extended {
            if k.down && !k.auto_repeat {
                self.host_key_down = true;
                self.host_key_used = false;
            } else if !k.down {
                if self.host_key_down && !self.host_key_used {
                    self.set_grab(!self.grab, out);
                }
                self.host_key_down = false;
            }
            return;
        }
        if self.host_key_down {
            if k.down {
                self.host_key_used = true;
                if key == u32::from(b'F') && !k.auto_repeat {
                    out.push(Action::ToggleFullscreen);
                }
                if key == u32::from(b'I') && !k.auto_repeat {
                    out.push(Action::ToggleOverlay);
                }
            }
            // Tombol yang sudah ditahan sebelum Ctrl kanan tetap perlu "up"-nya.
            if !self.keys_down.contains_key(&key) {
                return;
            }
        }
        if !self.grab && k.down && !k.auto_repeat {
            if key == vk::F1 {
                out.push(Action::ToggleOverlay);
                return;
            }
            if key == vk::F11 {
                out.push(Action::ToggleFullscreen);
                return;
            }
        }
        if key == vk::LWIN || key == vk::RWIN {
            self.win_down = k.down;
        }
        // Pesan jendela memberi modifier generik; bedakan sisinya.
        if key == vk::SHIFT {
            key = if k.scan_code == 0x36 {
                vk::RSHIFT
            } else {
                vk::LSHIFT
            };
        }
        if key == vk::CONTROL {
            key = vk::LCONTROL; // Ctrl kanan sudah ditangani sebagai host key
        }
        if key == vk::MENU {
            key = if k.extended { vk::RMENU } else { vk::LMENU };
        }
        let modifier = matches!(
            key,
            vk::LSHIFT | vk::RSHIFT | vk::LCONTROL | vk::LMENU | vk::RMENU | vk::LWIN | vk::RWIN
        );
        if modifier {
            if key == vk::LCONTROL
                && k.down
                && !self.keys_down.contains_key(&key)
                && k.next_is_altgr
            {
                self.altgr_ctrl = true;
            }
            if self.altgr_ctrl && (key == vk::LCONTROL || key == vk::RMENU) {
                if !k.down && key == vk::LCONTROL {
                    self.altgr_ctrl = false;
                }
                return;
            }
            if k.down && self.keys_down.contains_key(&key) {
                return; // modifier tidak auto-repeat
            }
        }

        let state = self.meta_state(mods);
        if !k.down {
            if let Some(held) = self.keys_down.remove(&key) {
                out.push(send_key(UP_KEY, 0, held.code, state));
            }
            return;
        }
        let shortcut = state & (meta::CTRL_ON | meta::ALT_ON | meta::META_ON) != 0;
        let types_text =
            k.produces_char && !matches!(key, vk::RETURN | vk::TAB | vk::BACK | vk::ESCAPE);
        if !shortcut && types_text {
            return; // WM_CHAR membawanya sebagai teks
        }
        let code = android_keycode(key, k.extended);
        if code == 0 {
            return;
        }
        let held = self
            .keys_down
            .entry(key)
            .and_modify(|h| h.repeat = h.repeat.saturating_add(1))
            .or_insert(Held { code, repeat: 0 });
        out.push(send_key(DOWN_KEY, held.repeat, held.code, state));
    }

    /// Satu unit UTF-16 dari `WM_CHAR`.
    pub fn char(&mut self, unit: u16, out: &mut Vec<Action>) {
        if self.host_key_down {
            return;
        }
        if (0xD800..=0xDBFF).contains(&unit) {
            self.high_surrogate = unit;
            return;
        }
        let high = std::mem::take(&mut self.high_surrogate);
        let units: Vec<u16> = if (0xDC00..=0xDFFF).contains(&unit) {
            if high == 0 {
                return;
            }
            vec![high, unit]
        } else {
            if unit < 0x20 || unit == 0x7F {
                return; // Enter, Tab, Backspace, Ctrl+huruf: dikirim sebagai tombol
            }
            vec![unit]
        };
        out.push(Action::Send(Message::Text(String::from_utf16_lossy(
            &units,
        ))));
    }

    #[allow(clippy::too_many_arguments)]
    fn mouse(
        &self,
        action: u8,
        button: u8,
        pos: (u16, u16),
        meta: u32,
        scroll: (f32, f32),
    ) -> Action {
        Action::Send(Message::Mouse(Mouse {
            action,
            button,
            buttons: u16::from(self.buttons),
            x: pos.0,
            y: pos.1,
            meta,
            scroll_h: scroll.0,
            scroll_v: scroll.1,
        }))
    }

    fn map(&self, client: (i32, i32), point: (i32, i32)) -> Option<((u16, u16), bool)> {
        Letterbox::new(client, self.video).map(|lb| lb.map(point.0, point.1, self.video))
    }

    pub fn mouse_move(
        &mut self,
        client: (i32, i32),
        point: (i32, i32),
        mods: &Modifiers,
        out: &mut Vec<Action>,
    ) {
        let Some((pos, inside)) = self.map(client, point) else {
            return;
        };
        if !inside && self.buttons == 0 {
            // Di atas bilah hitam: pointer sudah meninggalkan layar Android.
            self.leave(mods, out);
            return;
        }
        self.pointer_inside = true;
        if pos == self.last {
            return;
        }
        self.last = pos;
        out.push(self.mouse(MOVE, 0, pos, self.meta_state(mods), (0.0, 0.0)));
    }

    /// Pointer keluar jendela.
    pub fn leave(&mut self, mods: &Modifiers, out: &mut Vec<Action>) {
        if self.pointer_inside && self.buttons == 0 {
            self.pointer_inside = false;
            out.push(self.mouse(LEAVE, 0, self.last, self.meta_state(mods), (0.0, 0.0)));
        }
    }

    pub fn mouse_button(
        &mut self,
        which: u8,
        down: bool,
        client: (i32, i32),
        point: (i32, i32),
        mods: &Modifiers,
        out: &mut Vec<Action>,
    ) {
        let Some((pos, inside)) = self.map(client, point) else {
            return;
        };
        if down {
            if !inside || self.buttons & which != 0 {
                return;
            }
            if self.buttons == 0 {
                out.push(Action::Capture(true));
            }
            self.buttons |= which;
            self.pointer_inside = true;
        } else {
            if self.buttons & which == 0 {
                return;
            }
            self.buttons &= !which;
        }
        self.last = pos;
        let action = if down { DOWN } else { UP };
        out.push(self.mouse(action, which, pos, self.meta_state(mods), (0.0, 0.0)));
        if !down && self.buttons == 0 {
            out.push(Action::Capture(false));
        }
    }

    /// Roda mouse; `notches` = delta / 120 (touchpad memberi pecahan), `point` koordinat jendela.
    pub fn wheel(
        &mut self,
        notches: f32,
        horizontal: bool,
        client: (i32, i32),
        point: (i32, i32),
        mods: &Modifiers,
        out: &mut Vec<Action>,
    ) {
        let Some((pos, true)) = self.map(client, point) else {
            return;
        };
        let scroll = if horizontal {
            (notches, 0.0)
        } else {
            (0.0, notches)
        };
        out.push(self.mouse(SCROLL, 0, pos, self.meta_state(mods), scroll));
    }

    /// Jendela kehilangan fokus: lepaskan semua yang menurut Android masih ditahan.
    pub fn focus_lost(&mut self, out: &mut Vec<Action>) {
        self.release_all(out);
        self.host_key_down = false;
    }

    pub fn release_all(&mut self, out: &mut Vec<Action>) {
        for held in std::mem::take(&mut self.keys_down).into_values() {
            out.push(send_key(UP_KEY, 0, held.code, 0));
        }
        self.win_down = false;
        self.altgr_ctrl = false;
        for which in [
            button::LEFT,
            button::RIGHT,
            button::MIDDLE,
            button::BACK,
            button::FORWARD,
        ] {
            if self.buttons & which != 0 {
                self.buttons &= !which;
                out.push(self.mouse(UP, which, self.last, 0, (0.0, 0.0)));
            }
        }
        self.buttons = 0;
        out.push(Action::Capture(false));
    }

    fn set_grab(&mut self, on: bool, out: &mut Vec<Action>) {
        self.grab = on;
        if !on {
            self.win_down = false;
        }
        out.push(Action::GrabChanged(on));
    }
}

const DOWN_KEY: u8 = 0;
const UP_KEY: u8 = 1;

fn send_key(action: u8, repeat: u16, keycode: u32, meta: u32) -> Action {
    Action::Send(Message::Key(Key {
        action,
        repeat,
        keycode,
        meta,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIDEO: (u32, u32) = (1920, 1080);

    fn key(f: &mut Forwarder, vk: u32, down: bool, mods: Modifiers) -> Vec<Action> {
        press(
            f,
            KeyInput {
                vk,
                down,
                produces_char: (0x30..=0x5A).contains(&vk),
                ..Default::default()
            },
            mods,
        )
    }

    fn press(f: &mut Forwarder, k: KeyInput, mods: Modifiers) -> Vec<Action> {
        let mut out = Vec::new();
        f.key(&k, &mods, &mut out);
        out
    }

    fn right_ctrl(f: &mut Forwarder, down: bool) -> Vec<Action> {
        press(
            f,
            KeyInput {
                vk: vk::CONTROL,
                down,
                extended: true,
                ..Default::default()
            },
            Modifiers::default(),
        )
    }

    #[test]
    fn letters_are_text_and_ctrl_shortcuts_are_keys() {
        let mut f = Forwarder::new(VIDEO);
        assert!(key(&mut f, u32::from(b'A'), true, Modifiers::default()).is_empty());
        let mut out = Vec::new();
        f.char(u16::from(b'a'), &mut out);
        assert_eq!(out, [Action::Send(Message::Text("a".into()))]);

        let ctrl = Modifiers {
            left_ctrl: true,
            ..Default::default()
        };
        let down = key(&mut f, u32::from(b'C'), true, ctrl);
        let expected = meta::CTRL_ON | meta::CTRL_LEFT_ON;
        assert_eq!(down, [send_key(0, 0, 31, expected)]);
        // Auto-repeat menaikkan hitungan; "up" memakai keycode yang sama.
        assert_eq!(
            key(&mut f, u32::from(b'C'), true, ctrl),
            [send_key(0, 1, 31, expected)]
        );
        assert_eq!(
            key(&mut f, u32::from(b'C'), false, ctrl),
            [send_key(1, 0, 31, expected)]
        );
    }

    #[test]
    fn altgr_is_not_forwarded() {
        let mut f = Forwarder::new(VIDEO);
        let altgr = Modifiers {
            left_ctrl: true,
            right_alt: true,
            ..Default::default()
        };
        let fake_ctrl = KeyInput {
            vk: vk::CONTROL,
            down: true,
            next_is_altgr: true,
            ..Default::default()
        };
        assert!(press(&mut f, fake_ctrl, altgr).is_empty());
        let right_alt = KeyInput {
            vk: vk::MENU,
            down: true,
            extended: true,
            ..Default::default()
        };
        assert!(press(&mut f, right_alt, altgr).is_empty());
    }

    #[test]
    fn right_ctrl_toggles_grab_and_makes_local_shortcuts() {
        let mut f = Forwarder::new(VIDEO);
        assert!(right_ctrl(&mut f, true).is_empty());
        assert_eq!(right_ctrl(&mut f, false), [Action::GrabChanged(false)]);
        assert!(!f.grabbed());

        right_ctrl(&mut f, true);
        assert_eq!(
            key(&mut f, u32::from(b'F'), true, Modifiers::default()),
            [Action::ToggleFullscreen]
        );
        assert!(key(&mut f, u32::from(b'F'), false, Modifiers::default()).is_empty());
        // Sudah dipakai sebagai shortcut: grab tidak beralih.
        assert!(right_ctrl(&mut f, false).is_empty());
        assert!(!f.grabbed());
    }

    #[test]
    fn surrogate_pairs_become_one_text() {
        let mut f = Forwarder::new(VIDEO);
        let mut out = Vec::new();
        for unit in "😀".encode_utf16() {
            f.char(unit, &mut out);
        }
        f.char(0x0D, &mut out);
        assert_eq!(out, [Action::Send(Message::Text("😀".into()))]);
    }

    #[test]
    fn drag_captures_and_focus_loss_releases() {
        let mut f = Forwarder::new(VIDEO);
        let mods = Modifiers::default();
        let client = (960, 540);
        let mut out = Vec::new();
        f.mouse_button(button::LEFT, true, client, (100, 50), &mods, &mut out);
        assert_eq!(out[0], Action::Capture(true));
        assert!(matches!(
            out[1],
            Action::Send(Message::Mouse(Mouse {
                action: 1,
                button: 1,
                buttons: 1,
                x: 200,
                y: 100,
                ..
            }))
        ));
        out.clear();
        key(&mut f, vk::LSHIFT, true, mods);
        f.focus_lost(&mut out);
        assert_eq!(out[0], send_key(1, 0, 59, 0));
        assert!(matches!(
            out[1],
            Action::Send(Message::Mouse(Mouse {
                action: 2,
                buttons: 0,
                ..
            }))
        ));
        assert_eq!(f.buttons(), 0);
    }

    #[test]
    fn leaving_the_picture_sends_leave_once() {
        let mut f = Forwarder::new(VIDEO);
        let mods = Modifiers::default();
        let client = (2000, 1080); // bilah hitam 40 px di kiri dan kanan
        let mut out = Vec::new();
        f.mouse_move(client, (500, 500), &mods, &mut out);
        f.mouse_move(client, (10, 500), &mods, &mut out);
        f.mouse_move(client, (11, 500), &mods, &mut out);
        assert_eq!(out.len(), 2);
        assert!(matches!(
            out[1],
            Action::Send(Message::Mouse(Mouse { action: 4, .. }))
        ));
        // Klik di bilah hitam tidak dikirim.
        out.clear();
        f.mouse_button(button::LEFT, true, client, (10, 500), &mods, &mut out);
        assert!(out.is_empty());
    }
}
