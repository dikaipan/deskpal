# ADR-001: Versi dasar scrcpy untuk fork Windows client

- **Status:** Superseded by ADR-002 (2026-09-26). scrcpy dipakai hanya sebagai alat eksperimen M0 di luar repo (`D:\lelana-ref\scrcpy-v4.1`).
- **Tanggal:** 2026-09-26
- **Milestone:** M0

## Context
PLAN.md mewajibkan Windows client Phase 1 berupa fork client scrcpy "rilis stabil terbaru", dengan stack tercatat "C, SDL2, FFmpeg".

Rilis stabil terbaru per 2026-09-26: **scrcpy v4.1**
(tag `v4.1`, commit `2926c06c5dc3064ae6d8db706f1a98a37cfcf3f0`, sumber `https://github.com/Genymobile/scrcpy`).

Dependensi yang dipakai build Windows resmi v4.1 (`windows-client/app/deps/*.sh`):

| Dependensi | Versi |
|---|---|
| SDL | **3.4.12** (bukan SDL2) |
| FFmpeg | 8.1.2 |
| dav1d | 1.5.3 |
| libusb | 1.0.30 |
| platform-tools (adb) | 37.0.0 (hanya untuk eksperimen M0) |

Seri v4.x memakai **SDL3**. Seri terakhir berbasis SDL2 adalah v3.3.x (terbaru v3.3.4).

Temuan relevan dari server v4.1 (`NewDisplayCapture.java`) untuk `--new-display`:
- Flags selalu: `PUBLIC | PRESENTATION | OWN_CONTENT_ONLY | SUPPORTS_TOUCH | ROTATES_WITH_CONTENT` (+ `DESTROY_CONTENT_ON_REMOVAL`, `SHOULD_SHOW_SYSTEM_DECORATIONS` sesuai opsi).
- **Hanya API 33+:** `TRUSTED | OWN_DISPLAY_GROUP | ALWAYS_UNLOCKED | TOUCH_FEEDBACK_DISABLED`.
- **Hanya API 34+:** `OWN_FOCUS | DEVICE_DISPLAY_GROUP`.
- Artinya di Android 11–12 tidak ada `ALWAYS_UNLOCKED` → risiko "aplikasi berhenti saat HP terkunci" (PLAN §10) paling tinggi di versi ini. M0 harus menguji minimal satu HP Android 11/12.

## Options
1. **v4.1 (SDL3)** — terbaru, dapat perbaikan terbaru virtual display/flex display, SDL3 punya API keyboard grab dan HiDPI lebih baik (berguna untuk M4). Menyimpang dari kata "SDL2" di PLAN §1.
2. **v3.3.4 (SDL2)** — patuh literal pada PLAN §1, tapi fork dimulai dari cabang yang sudah tidak dikembangkan; porting perbaikan upstream ke depan makin sulit.

## Decision
Usulan: **Opsi 1 (v4.1, SDL3)**. Kata "SDL2" di PLAN §1 kemungkinan ditulis sebelum scrcpy pindah ke SDL3; tujuan keputusan terkunci adalah "fork client scrcpy C", yang tetap terpenuhi.
Salinan upstream sudah ditaruh di `windows-client/` (tanpa modifikasi). Jika Han memilih Opsi 2, ganti salinan dengan tag `v3.3.4` dan perbarui ADR ini.

## Consequences
- Wire format yang diikuti Phase 1 (PLAN §3.2-C) = format scrcpy **v4.1**. Server di HP (M3) harus meniru framing versi ini.
- Build Windows: cross-compile dari Linux (WSL Ubuntu) memakai `release/build_windows.sh`, dibungkus `tools/scripts/build-client.ps1`. Alternatif MSYS2 didokumentasikan upstream di `windows-client/doc/build.md`.
- File `.sh` wajib LF; repo memakai `.gitattributes` dan `core.autocrlf=false`.
- PLAN.md §1 perlu diperbarui menjadi "SDL3" jika opsi ini disetujui.
