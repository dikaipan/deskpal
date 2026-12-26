//! Virtual-key Windows -> `KEYCODE_*` Android dan flag `META_*` (ADR-007), sama dengan `KeyMap.cpp`.

/// `android.view.KeyEvent.META_*`.
pub mod meta {
    pub const SHIFT_ON: u32 = 0x1;
    pub const SHIFT_LEFT_ON: u32 = 0x40;
    pub const SHIFT_RIGHT_ON: u32 = 0x80;
    pub const ALT_ON: u32 = 0x2;
    pub const ALT_LEFT_ON: u32 = 0x10;
    pub const ALT_RIGHT_ON: u32 = 0x20;
    pub const CTRL_ON: u32 = 0x1000;
    pub const CTRL_LEFT_ON: u32 = 0x2000;
    pub const META_ON: u32 = 0x10000;
    pub const META_LEFT_ON: u32 = 0x20000;
    pub const CAPS_LOCK_ON: u32 = 0x10_0000;
    pub const NUM_LOCK_ON: u32 = 0x20_0000;
}

/// Virtual-key Windows yang dipakai penerus input.
pub mod vk {
    pub const BACK: u32 = 0x08;
    pub const TAB: u32 = 0x09;
    pub const RETURN: u32 = 0x0D;
    pub const SHIFT: u32 = 0x10;
    pub const CONTROL: u32 = 0x11;
    pub const MENU: u32 = 0x12;
    pub const ESCAPE: u32 = 0x1B;
    pub const SPACE: u32 = 0x20;
    pub const LWIN: u32 = 0x5B;
    pub const RWIN: u32 = 0x5C;
    pub const F1: u32 = 0x70;
    pub const F4: u32 = 0x73;
    pub const F11: u32 = 0x7A;
    pub const LSHIFT: u32 = 0xA0;
    pub const RSHIFT: u32 = 0xA1;
    pub const LCONTROL: u32 = 0xA2;
    pub const RCONTROL: u32 = 0xA3;
    pub const LMENU: u32 = 0xA4;
    pub const RMENU: u32 = 0xA5;
}

/// Keycode Android untuk virtual-key `key`; 0 = tidak ada padanan.
/// `extended` = bit 24 lParam (membedakan Enter numpad).
pub fn android_keycode(key: u32, extended: bool) -> u32 {
    match key {
        0x41..=0x5A => 29 + (key - 0x41),  // A..Z
        0x30..=0x39 => 7 + (key - 0x30),   // 0..9
        0x70..=0x7B => 131 + (key - 0x70), // F1..F12
        0x60..=0x69 => 144 + (key - 0x60), // NUMPAD_0..9
        vk::RETURN => {
            if extended {
                160
            } else {
                66
            }
        }
        vk::ESCAPE => 111,
        vk::BACK => 67,
        0x2E => 112, // FORWARD_DEL
        vk::TAB => 61,
        vk::SPACE => 62,
        0x26 => 19,  // atas
        0x28 => 20,  // bawah
        0x25 => 21,  // kiri
        0x27 => 22,  // kanan
        0x24 => 122, // MOVE_HOME
        0x23 => 123, // MOVE_END
        0x21 => 92,  // PAGE_UP
        0x22 => 93,  // PAGE_DOWN
        0x2D => 124, // INSERT
        0x14 => 115, // CAPS_LOCK
        0x91 => 116, // SCROLL_LOCK
        0x13 => 121, // BREAK
        0x2C => 120, // SYSRQ
        0x90 => 143, // NUM_LOCK
        0x5D => 82,  // MENU
        0xBC => 55,  // ,
        0xBE => 56,  // .
        0xBD => 69,  // -
        0xBB => 70,  // =
        0xDB => 71,  // [
        0xDD => 72,  // ]
        0xDC => 73,  // backslash
        0xBA => 74,  // ;
        0xDE => 75,  // '
        0xBF => 76,  // /
        0xC0 => 68,  // `
        0x6F => 154, // NUMPAD_DIVIDE
        0x6A => 155,
        0x6D => 156,
        0x6B => 157,
        0x6E => 158,
        vk::LWIN => 117,
        vk::RWIN => 118,
        vk::LSHIFT => 59,
        vk::RSHIFT => 60,
        vk::LCONTROL => 113,
        vk::RCONTROL => 114,
        vk::LMENU => 57,
        vk::RMENU => 58,
        0xAF => 24,  // VOLUME_UP
        0xAE => 25,  // VOLUME_DOWN
        0xAD => 164, // VOLUME_MUTE
        0xB3 => 85,  // MEDIA_PLAY_PAUSE
        0xB2 => 86,
        0xB0 => 87,
        0xB1 => 88,
        0xA6 => 4,   // BACK
        0xA7 => 125, // FORWARD
        _ => 0,
    }
}
