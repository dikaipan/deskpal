#include "input/InputForwarder.h"

#include "input/KeyMap.h"

#include <windowsx.h>

#include <algorithm>
#include <string>

namespace deskpal {

namespace {
constexpr UINT WM_APP_HOOK_KEY = WM_APP + 20;  // wParam = vk, lParam = kHookUp | kHookExtended
constexpr LPARAM kHookUp = 1, kHookExtended = 2;

// Deskpal Link MOUSE actions and buttons (protocol/PROTOCOL.md); buttons equal Android BUTTON_*.
enum MouseAction : uint8_t { kMove = 0, kDown = 1, kUp = 2, kScroll = 3, kLeave = 4 };
constexpr uint8_t kButtonLeft = 1, kButtonRight = 2, kButtonMiddle = 4, kButtonBack = 8, kButtonForward = 16;

bool KeyDown(int vk) { return (GetKeyState(vk) & 0x8000) != 0; }

std::string Utf8(const wchar_t* s, int n) {
    std::string out(static_cast<size_t>(n) * 4, '\0');
    const int len = WideCharToMultiByte(CP_UTF8, 0, s, n, out.data(), static_cast<int>(out.size()), nullptr, nullptr);
    out.resize(len > 0 ? len : 0);
    return out;
}
}  // namespace

InputForwarder* InputForwarder::hookOwner_ = nullptr;

InputForwarder::~InputForwarder() {
    if (hook_) UnhookWindowsHookEx(hook_);
    if (hookOwner_ == this) hookOwner_ = nullptr;
}

void InputForwarder::Init(HWND hwnd, LinkClient* link, uint16_t videoWidth, uint16_t videoHeight) {
    hwnd_ = hwnd;
    link_ = link;
    videoWidth_ = videoWidth;
    videoHeight_ = videoHeight;
    hookOwner_ = this;
    // The hook runs on this (UI) thread's message loop; it only acts while our window is in front.
    hook_ = SetWindowsHookExW(WH_KEYBOARD_LL, &InputForwarder::HookProc, GetModuleHandleW(nullptr), 0);
    if (!hook_) DESKPAL_LOG("keyboard hook failed (%lu): Win/Alt+Tab stay with Windows", GetLastError());
    if (onGrabChanged) onGrabChanged(grab_);
}

LRESULT CALLBACK InputForwarder::HookProc(int code, WPARAM wParam, LPARAM lParam) {
    InputForwarder* self = hookOwner_;
    if (code == HC_ACTION && self && self->grab_ && GetForegroundWindow() == self->hwnd_) {
        const auto* k = reinterpret_cast<const KBDLLHOOKSTRUCT*>(lParam);
        const bool alt = (k->flags & LLKHF_ALTDOWN) != 0;
        const bool ctrl = (GetAsyncKeyState(VK_CONTROL) & 0x8000) != 0;
        const DWORD vk = k->vkCode;
        // Only the combinations Windows would act on before our window sees them.
        const bool system = vk == VK_LWIN || vk == VK_RWIN || (alt && (vk == VK_TAB || vk == VK_ESCAPE || vk == VK_SPACE)) ||
                            (ctrl && vk == VK_ESCAPE);
        if (system) {
            LPARAM flags = 0;
            if (k->flags & LLKHF_UP) flags |= kHookUp;
            if (k->flags & LLKHF_EXTENDED) flags |= kHookExtended;
            PostMessageW(self->hwnd_, WM_APP_HOOK_KEY, vk, flags);
            return 1;  // swallowed: Windows never sees it
        }
    }
    return CallNextHookEx(nullptr, code, wParam, lParam);
}

bool InputForwarder::HandleMessage(UINT msg, WPARAM wParam, LPARAM lParam, LRESULT& result) {
    result = 0;
    if (!link_) return false;  // before Init()
    switch (msg) {
        case WM_KEYDOWN:
        case WM_SYSKEYDOWN:
        case WM_KEYUP:
        case WM_SYSKEYUP: {
            const bool down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            const auto vk = static_cast<unsigned>(wParam);
            // Without grab, Alt+F4 keeps closing the window.
            if (!grab_ && down && vk == VK_F4 && KeyDown(VK_MENU)) return false;
            OnKey(vk, down, (lParam & (1 << 24)) != 0, down && (lParam & (1 << 30)) != 0,
                  static_cast<unsigned>((lParam >> 16) & 0xFF));
            return true;
        }
        case WM_APP_HOOK_KEY:
            OnKey(static_cast<unsigned>(wParam), !(lParam & kHookUp), (lParam & kHookExtended) != 0, false);
            return true;
        case WM_CHAR:
            OnChar(static_cast<wchar_t>(wParam));
            return true;
        case WM_SYSCHAR:     // Alt+letter: already sent as a key event; swallow the menu beep
        case WM_DEADCHAR:
        case WM_SYSDEADCHAR:
            return true;
        case WM_MOUSEMOVE:
            OnMouseMove(lParam);
            return true;
        case WM_LBUTTONDOWN: case WM_LBUTTONDBLCLK: OnMouseButton(kButtonLeft, true, lParam); return true;
        case WM_LBUTTONUP: OnMouseButton(kButtonLeft, false, lParam); return true;
        case WM_RBUTTONDOWN: case WM_RBUTTONDBLCLK: OnMouseButton(kButtonRight, true, lParam); return true;
        case WM_RBUTTONUP: OnMouseButton(kButtonRight, false, lParam); return true;
        case WM_MBUTTONDOWN: case WM_MBUTTONDBLCLK: OnMouseButton(kButtonMiddle, true, lParam); return true;
        case WM_MBUTTONUP: OnMouseButton(kButtonMiddle, false, lParam); return true;
        case WM_XBUTTONDOWN: case WM_XBUTTONDBLCLK:
        case WM_XBUTTONUP:
            OnMouseButton(GET_XBUTTON_WPARAM(wParam) == XBUTTON1 ? kButtonBack : kButtonForward,
                          msg != WM_XBUTTONUP, lParam);
            result = TRUE;
            return true;
        case WM_MOUSEWHEEL: OnWheel(wParam, lParam, false); return true;
        case WM_MOUSEHWHEEL: OnWheel(wParam, lParam, true); result = TRUE; return true;
        case WM_MOUSELEAVE:
            trackingLeave_ = false;
            if (pointerInside_ && buttons_ == 0) {
                pointerInside_ = false;
                link_->SendMouse(kLeave, 0, 0, lastX_, lastY_, MetaState(), 0, 0);
            }
            return true;
        case WM_CAPTURECHANGED:
            if (buttons_ && reinterpret_cast<HWND>(lParam) != hwnd_) ReleaseAll();
            return false;
        case WM_KILLFOCUS:
            ReleaseAll();
            hostKeyDown_ = false;
            return false;
        default:
            return false;
    }
}

uint32_t InputForwarder::MetaState() const {
    using namespace input;
    const bool altGr = AltGrDown();
    uint32_t meta = 0;
    if (KeyDown(VK_LSHIFT)) meta |= kMetaShiftOn | kMetaShiftLeftOn;
    if (KeyDown(VK_RSHIFT)) meta |= kMetaShiftOn | kMetaShiftRightOn;
    // Right Ctrl is the host key; AltGr arrives as a fake Left Ctrl + Right Alt.
    if (KeyDown(VK_LCONTROL) && !altGr) meta |= kMetaCtrlOn | kMetaCtrlLeftOn;
    if (KeyDown(VK_LMENU)) meta |= kMetaAltOn | kMetaAltLeftOn;
    if (KeyDown(VK_RMENU) && !altGr) meta |= kMetaAltOn | kMetaAltRightOn;
    if (winDown_) meta |= kMetaMetaOn | kMetaMetaLeftOn;
    if (GetKeyState(VK_CAPITAL) & 1) meta |= kMetaCapsLockOn;
    if (GetKeyState(VK_NUMLOCK) & 1) meta |= kMetaNumLockOn;
    return meta;
}

bool InputForwarder::AltGrDown() const { return KeyDown(VK_RMENU) && KeyDown(VK_LCONTROL); }

bool InputForwarder::NextKeyIsAltGr() const {
    // Windows sends AltGr as Left Ctrl immediately followed by Right Alt with the same timestamp.
    MSG next;
    return PeekMessageW(&next, hwnd_, WM_KEYFIRST, WM_KEYLAST, PM_NOREMOVE) &&
           (next.message == WM_KEYDOWN || next.message == WM_SYSKEYDOWN) && next.wParam == VK_MENU &&
           (next.lParam & (1 << 24)) && next.time == static_cast<DWORD>(GetMessageTime());
}

void InputForwarder::OnKey(unsigned vk, bool down, bool extended, bool autoRepeat, unsigned scanCode) {
    // Host key: Right Ctrl. Tapped alone it toggles grab; held, it makes local shortcuts.
    if (vk == VK_CONTROL && extended) {
        if (down && !autoRepeat) {
            hostKeyDown_ = true;
            hostKeyUsed_ = false;
        } else if (!down) {
            if (hostKeyDown_ && !hostKeyUsed_) SetGrab(!grab_);
            hostKeyDown_ = false;
        }
        return;
    }
    if (hostKeyDown_) {
        if (down) {
            hostKeyUsed_ = true;
            if (vk == 'F' && !autoRepeat && onToggleFullscreen) onToggleFullscreen();
            if (vk == 'I' && !autoRepeat && onToggleOverlay) onToggleOverlay();
        }
        if (!keysDown_.count(vk)) return;  // a key released after Right Ctrl was pressed still needs its up
    }
    if (!grab_ && down && !autoRepeat) {
        if (vk == VK_F1 && onToggleOverlay) return onToggleOverlay();
        if (vk == VK_F11 && onToggleFullscreen) return onToggleFullscreen();
    }
    if (vk == VK_LWIN || vk == VK_RWIN) winDown_ = down;
    // Window messages report generic modifiers; tell the sides apart (Right Shift = scan code 0x36).
    if (vk == VK_SHIFT) vk = scanCode == 0x36 ? VK_RSHIFT : VK_LSHIFT;
    if (vk == VK_CONTROL) vk = VK_LCONTROL;  // Right Ctrl is the host key, handled above
    if (vk == VK_MENU) vk = extended ? VK_RMENU : VK_LMENU;
    const bool modifier = vk == VK_LSHIFT || vk == VK_RSHIFT || vk == VK_LCONTROL || vk == VK_LMENU ||
                          vk == VK_RMENU || vk == VK_LWIN || vk == VK_RWIN;
    if (modifier) {
        if (vk == VK_LCONTROL && down && !keysDown_.count(vk) && NextKeyIsAltGr()) altGrCtrl_ = true;
        if (altGrCtrl_ && (vk == VK_LCONTROL || vk == VK_RMENU)) {
            if (!down && vk == VK_LCONTROL) altGrCtrl_ = false;
            return;
        }
        if (down && keysDown_.count(vk)) return;  // no auto-repeat for modifiers
    }

    const uint32_t code = input::AndroidKeyCode(vk, extended);
    if (!down) {
        auto it = keysDown_.find(vk);
        if (it == keysDown_.end()) return;
        const uint32_t heldCode = it->second.code;
        keysDown_.erase(it);
        link_->SendKey(1, 0, heldCode, MetaState());
        return;
    }
    const uint32_t meta = MetaState();
    const bool shortcut = (meta & (input::kMetaCtrlOn | input::kMetaAltOn | input::kMetaMetaOn)) != 0;
    const bool producesChar = MapVirtualKeyW(vk, MAPVK_VK_TO_CHAR) != 0 && vk != VK_RETURN && vk != VK_TAB &&
                              vk != VK_BACK && vk != VK_ESCAPE;
    if (!shortcut && producesChar) return;  // WM_CHAR brings it as text, through the Windows layout
    if (code == 0) return;
    auto [it, inserted] = keysDown_.try_emplace(vk, HeldKey{code, 0});
    if (!inserted) ++it->second.repeat;
    link_->SendKey(0, it->second.repeat, it->second.code, meta);
}

void InputForwarder::OnChar(wchar_t ch) {
    if (hostKeyDown_) return;
    if (ch >= 0xD800 && ch <= 0xDBFF) {
        highSurrogate_ = ch;
        return;
    }
    if (ch >= 0xDC00 && ch <= 0xDFFF) {
        if (!highSurrogate_) return;
        const wchar_t pair[2] = {highSurrogate_, ch};
        highSurrogate_ = 0;
        link_->SendText(Utf8(pair, 2));
        return;
    }
    highSurrogate_ = 0;
    if (ch < 0x20 || ch == 0x7F) return;  // Enter, Tab, Backspace, Ctrl+letter: sent as keys
    link_->SendText(Utf8(&ch, 1));
}

bool InputForwarder::MapPoint(int cx, int cy, uint16_t& x, uint16_t& y) const {
    // Same letterbox as Renderer::Present.
    RECT rc;
    GetClientRect(hwnd_, &rc);
    const double cw = rc.right, ch = rc.bottom;
    if (cw <= 0 || ch <= 0 || !videoWidth_ || !videoHeight_) return false;
    const double scale = std::min(cw / videoWidth_, ch / videoHeight_);
    const double ox = (cw - videoWidth_ * scale) / 2, oy = (ch - videoHeight_ * scale) / 2;
    const double vx = (cx - ox) / scale, vy = (cy - oy) / scale;
    const bool inside = vx >= 0 && vy >= 0 && vx < videoWidth_ && vy < videoHeight_;
    x = static_cast<uint16_t>(std::clamp(vx, 0.0, videoWidth_ - 1.0));
    y = static_cast<uint16_t>(std::clamp(vy, 0.0, videoHeight_ - 1.0));
    return inside;
}

void InputForwarder::OnMouseMove(LPARAM lParam) {
    if (!trackingLeave_) {
        TRACKMOUSEEVENT tme{sizeof(tme), TME_LEAVE, hwnd_, 0};
        trackingLeave_ = TrackMouseEvent(&tme) != FALSE;
    }
    uint16_t x, y;
    const bool inside = MapPoint(GET_X_LPARAM(lParam), GET_Y_LPARAM(lParam), x, y);
    if (!inside && buttons_ == 0) {
        // Over the black bars: the pointer has left the Android screen.
        if (pointerInside_) {
            pointerInside_ = false;
            link_->SendMouse(kLeave, 0, 0, lastX_, lastY_, MetaState(), 0, 0);
        }
        return;
    }
    pointerInside_ = true;
    if (x == lastX_ && y == lastY_) return;
    lastX_ = x;
    lastY_ = y;
    link_->SendMouse(kMove, 0, buttons_, x, y, MetaState(), 0, 0);
}

void InputForwarder::OnMouseButton(uint8_t button, bool down, LPARAM lParam) {
    uint16_t x, y;
    const bool inside = MapPoint(GET_X_LPARAM(lParam), GET_Y_LPARAM(lParam), x, y);
    if (down) {
        if (!inside || (buttons_ & button)) return;
        if (!buttons_) SetCapture(hwnd_);  // keep drags going when the pointer leaves the window
        buttons_ |= button;
        pointerInside_ = true;
    } else {
        if (!(buttons_ & button)) return;
        buttons_ &= ~button;
    }
    lastX_ = x;
    lastY_ = y;
    link_->SendMouse(down ? kDown : kUp, button, buttons_, x, y, MetaState(), 0, 0);
    if (!down && !buttons_ && GetCapture() == hwnd_) ReleaseCapture();
}

void InputForwarder::OnWheel(WPARAM wParam, LPARAM lParam, bool horizontal) {
    POINT p{GET_X_LPARAM(lParam), GET_Y_LPARAM(lParam)};  // screen coordinates for wheel messages
    ScreenToClient(hwnd_, &p);
    uint16_t x, y;
    if (!MapPoint(p.x, p.y, x, y)) return;
    // One notch = 120; touchpads send smaller steps, which become fractional (smooth) scrolls.
    const float amount = GET_WHEEL_DELTA_WPARAM(wParam) / static_cast<float>(WHEEL_DELTA);
    link_->SendMouse(kScroll, 0, buttons_, x, y, MetaState(), horizontal ? amount : 0.0f, horizontal ? 0.0f : amount);
}

void InputForwarder::SetGrab(bool on) {
    grab_ = on;
    if (!on) winDown_ = false;
    DESKPAL_LOG("keyboard grab %s", on ? "on" : "off");
    if (onGrabChanged) onGrabChanged(on);
}

void InputForwarder::ReleaseAll() {
    const uint32_t meta = 0;
    for (const auto& [vk, held] : keysDown_) link_->SendKey(1, 0, held.code, meta);
    keysDown_.clear();
    winDown_ = false;
    altGrCtrl_ = false;
    for (uint8_t b : {kButtonLeft, kButtonRight, kButtonMiddle}) {
        if (buttons_ & b) {
            buttons_ &= ~b;
            link_->SendMouse(kUp, b, buttons_, lastX_, lastY_, meta, 0, 0);
        }
    }
    buttons_ = 0;
    if (GetCapture() == hwnd_) ReleaseCapture();
}

}  // namespace deskpal
