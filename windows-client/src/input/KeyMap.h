#pragma once

// Windows virtual-key codes -> Android KeyEvent keycodes and meta-state flags (M4, ADR-007).
// Values are from the Android SDK reference (android.view.KeyEvent).

#include <cstdint>

namespace deskpal::input {

// android.view.KeyEvent.META_*
inline constexpr uint32_t kMetaShiftOn = 0x1, kMetaShiftLeftOn = 0x40, kMetaShiftRightOn = 0x80;
inline constexpr uint32_t kMetaAltOn = 0x2, kMetaAltLeftOn = 0x10, kMetaAltRightOn = 0x20;
inline constexpr uint32_t kMetaCtrlOn = 0x1000, kMetaCtrlLeftOn = 0x2000, kMetaCtrlRightOn = 0x4000;
inline constexpr uint32_t kMetaMetaOn = 0x10000, kMetaMetaLeftOn = 0x20000;
inline constexpr uint32_t kMetaCapsLockOn = 0x100000, kMetaNumLockOn = 0x200000;

// Android keycode for a Windows virtual key, or 0 when there is no sensible mapping.
// [extended] is lParam bit 24 (tells numpad Enter from main Enter).
uint32_t AndroidKeyCode(unsigned vk, bool extended);

}  // namespace deskpal::input
