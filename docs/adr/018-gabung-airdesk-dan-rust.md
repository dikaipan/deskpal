# ADR-018: Gabungkan AirDesk ke LELANA; client Windows dan relay dalam Rust

- **Status:** Accepted
- **Tanggal:** 2026-12-21
- **Milestone:** R0 (lihat `docs/MERGE-PLAN.md`)
- **Disetujui oleh:** Han, 2026-12-21 (D1–D7 di `docs/MERGE-PLAN.md` §7 sesuai usulan)
- **Menggantikan sebagian:** ADR-002 (bahasa client Windows), ADR-016 (kalimat "tanpa dependensi baru" untuk client)

## Context
Han memiliki dua proyek dengan inti yang sama: AirDesk (remote Android lewat internet, dashboard web + relay Node.js, Android Kotlin dengan MediaProjection/Accessibility/WebRTC) dan LELANA (desktop Android di laptop lewat LAN, client C++ native, Android Kotlin dengan Lelana Starter). Han meminta keduanya digabung menjadi satu dan ditulis dalam Rust.

Fakta:
- API yang dibutuhkan di Android (MediaProjection, AccessibilityService, MediaCodec, Compose, hidden API lewat Binder) hanya tersedia dari JVM. Android tidak bisa sepenuhnya Rust.
- Client C++ LELANA (±5.500 baris) sudah diuji di iQOO I2401: TLS USB, pairing, reconnect, rotasi, audio "Laptop saja". Baseline latency USB p95 106,6 ms (APK22).
- AirDesk relay ±300 baris; jalur internetnya belum pernah diuji di jaringan nyata.
- Rust 1.100.0 sudah terpasang, hanya target `x86_64-pc-windows-gnu`.

## Options
1. **Tetap terpisah.** Tidak ada risiko migrasi, tetapi dua basis kode untuk masalah yang sama.
2. **Gabung, tetap C++ di Windows, relay Node.js.** Paling murah, tetapi ada tiga bahasa di luar Android dan relay tanpa tipe yang kuat.
3. **Gabung, Rust untuk client Windows + relay + crate protokol; Kotlin tetap di Android.** Satu bahasa di luar HP, parsing protokol dan relay aman memori. Biayanya: menulis ulang client dan mengulang verifikasi.
4. **Gabung, Rust juga di Android lewat JNI.** Berbagi kode protokol dengan HP, tetapi mengganti implementasi Kotlin yang sudah teruji. Risiko tinggi, manfaat kecil.

## Decision
Opsi 3, dengan rincian di `docs/MERGE-PLAN.md`:
- LELANA menjadi basis repo dan produk. AirDesk dibekukan lalu diarsipkan.
- Client Windows ditulis ulang dalam Rust secara bertahap (R1–R5). Client C++ tetap dipakai sampai paritas terbukti di perangkat nyata.
- Relay internet dalam Rust (R7) sebagai rendezvous + pipa byte buta. TLS mutual Lelana Link tetap end-to-end.
- Mode Mirror/bantuan dari AirDesk masuk ke `android-host` dalam Kotlin (R6), memakai jalur video H.264 Lelana Link.
- Wire protocol Lelana Link tidak berubah.
- Crate yang diizinkan: `windows` (client), `tokio`, `rustls`, `tokio-rustls` (relay). Selebihnya lewat ADR dan dicatat di NOTICE.
- Tidak ada web client (D2), kecuali Han memutuskan lain.

## Consequences
- PLAN.md §1 perlu diperbarui bila diterima: baris "Windows client" dan "Dependensi pihak ketiga".
- Verifikasi perangkat untuk client harus diulang di R2–R5. Pembandingnya angka M9 dari client C++.
- Build membutuhkan target `x86_64-pc-windows-msvc` dan Visual Studio Build Tools (sudah ada untuk C++).
- Banyak `unsafe` di lapisan COM/D3D11/Media Foundation. Keamanan memori terutama didapat pada jaringan, parsing, dan relay.
- Relay membutuhkan domain dan VPS, serta pembatasan penyalahgunaan.
- Bila trust store C++ tidak dapat dibaca persis oleh Rust, semua laptop harus pairing ulang. R1 harus membuktikannya sebelum pekerjaan lain dimulai.
