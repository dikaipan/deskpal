#pragma once

// Minimal SVG geometry used by the native Win32 navigation rail. Coordinates are in a 24x24 viewBox.
namespace deskpal::navicons {
inline constexpr char back[] = R"(<svg viewBox="0 0 24 24"><polyline points="14,5 7,12 14,19"/><polyline points="7,12 21,12"/></svg>)";
inline constexpr char desktop[] = R"(<svg viewBox="0 0 24 24"><polyline points="3,11 12,4 21,11"/><polyline points="5,10 5,20 19,20 19,10"/><polyline points="9,20 9,14 15,14 15,20"/></svg>)";
inline constexpr char start[] = R"(<svg viewBox="0 0 24 24"><polyline points="3,3 10,3 10,10 3,10 3,3"/><polyline points="14,3 21,3 21,10 14,10 14,3"/><polyline points="3,14 10,14 10,21 3,21 3,14"/><polyline points="14,14 21,14 21,21 14,21 14,14"/></svg>)";
}  // namespace deskpal::navicons
