# ADR-002: Semua kode ditulis sendiri; Windows client C++ native

- **Status:** Accepted; bahasa client Windows digantikan ADR-018 (Rust, 2026-12-21). Aturan "semua kode ditulis sendiri" tetap berlaku.
- **Tanggal:** 2026-09-26
- **Milestone:** M0
- **Disetujui oleh:** Han
- **Menggantikan:** ADR-001 dan keputusan PLAN §1 "Fork client scrcpy (C, SDL2, FFmpeg)"

## Context
PLAN awal memakai fork client scrcpy untuk Phase 1 dan format wire kompatibel scrcpy. Han memutuskan LELANA harus menjadi produk dengan kode milik sendiri sepenuhnya, bukan turunan proyek lain.

Hasil M0 sejauh ini (Samsung Galaxy Z Fold5, Android 16, One UI) sudah memberi bukti yang dibutuhkan:
- Layar virtual 1920×1080 bisa dibuat dan aplikasi (Chrome) bisa diluncurkan ke sana.
- Dengan DPI 160 Chrome memakai layout layar besar.
- Layar virtual **tidak** mendapat launcher/taskbar/navigation bar bawaan Samsung (layar kosong = hitam). Launcher sendiri (M5) wajib.
- Aplikasi single-instance (Chrome) berpindah antar display.

## Options
1. Tetap fork scrcpy client (C, SDL3, FFmpeg) — cepat ke demo, tapi produk bergantung pada kode dan desain pihak lain.
2. **C++ native: Win32 + Direct3D 11 + Media Foundation + Schannel + WASAPI** — hanya komponen bawaan Windows, installer kecil, latency bisa dikontrol penuh.
3. Rust native — aman memori, tooling Windows lebih berat.
4. C# / .NET — UI cepat, kontrol latency lebih sulit, butuh runtime.

Untuk hak akses sistem di HP: Shizuku tetap dipakai (aplikasi terpisah yang di-install user, library API-nya dicatat di NOTICE). Mengganti Shizuku dengan mekanisme sendiri ditunda, bisa dievaluasi di Phase 2 lewat ADR baru.

## Decision
- **Tidak ada kode scrcpy di repo.** Salinan scrcpy dan build-nya dipindah ke `D:\lelana-ref\` (di luar repo) sebagai alat eksperimen dan bahan baca perilaku API Android saja. Tidak ada copy-paste atau adaptasi kode.
- **Windows client: Opsi 2 (C++20, CMake, MSVC).**
- **Protokol wire milik sendiri (Lelana Link)**, didokumentasikan di `protocol/PROTOCOL.md`.
- Android host tetap Kotlin + Compose + Shizuku seperti rencana.

## Consequences
- M3 lebih berat: client video (koneksi, decode Media Foundation, render D3D11, overlay statistik) ditulis dari nol. Estimasi M3 naik dari 2–3 minggu menjadi ±4 minggu.
- Tidak perlu WSL/cross-compile. Build client butuh **Visual Studio 2022 Build Tools** (workload "Desktop development with C++") + CMake.
- Tidak ada kewajiban lisensi Apache terkait scrcpy. NOTICE hanya berisi dependensi yang disetujui (Shizuku API, AndroidX, Kotlin).
- Eksperimen perilaku saat HP terkunci (E6) dan HP Android 11/12 diuji di M2 dengan kode sendiri.
- Kodek audio Opus di Windows: cek dukungan Media Foundation di M8; jika tidak cukup, ADR baru untuk libopus.
