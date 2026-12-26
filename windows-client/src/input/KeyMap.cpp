#include "input/KeyMap.h"

#include <windows.h>

namespace deskpal::input {

uint32_t AndroidKeyCode(unsigned vk, bool extended) {
    if (vk >= 'A' && vk <= 'Z') return 29 + (vk - 'A');           // KEYCODE_A..Z
    if (vk >= '0' && vk <= '9') return 7 + (vk - '0');            // KEYCODE_0..9
    if (vk >= VK_F1 && vk <= VK_F12) return 131 + (vk - VK_F1);   // KEYCODE_F1..F12
    if (vk >= VK_NUMPAD0 && vk <= VK_NUMPAD9) return 144 + (vk - VK_NUMPAD0);  // KEYCODE_NUMPAD_0..9
    switch (vk) {
        case VK_RETURN: return extended ? 160 : 66;  // NUMPAD_ENTER / ENTER
        case VK_ESCAPE: return 111;
        case VK_BACK: return 67;     // DEL (backspace)
        case VK_DELETE: return 112;  // FORWARD_DEL
        case VK_TAB: return 61;
        case VK_SPACE: return 62;
        case VK_UP: return 19;
        case VK_DOWN: return 20;
        case VK_LEFT: return 21;
        case VK_RIGHT: return 22;
        case VK_HOME: return 122;  // MOVE_HOME
        case VK_END: return 123;   // MOVE_END
        case VK_PRIOR: return 92;  // PAGE_UP
        case VK_NEXT: return 93;   // PAGE_DOWN
        case VK_INSERT: return 124;
        case VK_CAPITAL: return 115;
        case VK_SCROLL: return 116;
        case VK_PAUSE: return 121;     // BREAK
        case VK_SNAPSHOT: return 120;  // SYSRQ
        case VK_NUMLOCK: return 143;
        case VK_APPS: return 82;       // MENU
        case VK_OEM_COMMA: return 55;
        case VK_OEM_PERIOD: return 56;
        case VK_OEM_MINUS: return 69;
        case VK_OEM_PLUS: return 70;   // EQUALS
        case VK_OEM_4: return 71;      // LEFT_BRACKET
        case VK_OEM_6: return 72;      // RIGHT_BRACKET
        case VK_OEM_5: return 73;      // BACKSLASH
        case VK_OEM_1: return 74;      // SEMICOLON
        case VK_OEM_7: return 75;      // APOSTROPHE
        case VK_OEM_2: return 76;      // SLASH
        case VK_OEM_3: return 68;      // GRAVE
        case VK_DIVIDE: return 154;
        case VK_MULTIPLY: return 155;
        case VK_SUBTRACT: return 156;
        case VK_ADD: return 157;
        case VK_DECIMAL: return 158;
        case VK_LWIN: return 117;  // META_LEFT
        case VK_RWIN: return 118;  // META_RIGHT
        case VK_LSHIFT: return 59;
        case VK_RSHIFT: return 60;
        case VK_LCONTROL: return 113;
        case VK_RCONTROL: return 114;
        case VK_LMENU: return 57;  // ALT_LEFT
        case VK_RMENU: return 58;  // ALT_RIGHT
        case VK_VOLUME_UP: return 24;
        case VK_VOLUME_DOWN: return 25;
        case VK_VOLUME_MUTE: return 164;
        case VK_MEDIA_PLAY_PAUSE: return 85;
        case VK_MEDIA_STOP: return 86;
        case VK_MEDIA_NEXT_TRACK: return 87;
        case VK_MEDIA_PREV_TRACK: return 88;
        case VK_BROWSER_BACK: return 4;      // BACK
        case VK_BROWSER_FORWARD: return 125; // FORWARD
        default: return 0;
    }
}

}  // namespace deskpal::input
