# ADR-017 — Desain mobile editorial dan aset font

## Context
Han menolak hasil UI awal dan meminta secara eksplisit skill frontend-design untuk redesign total mobile (2026-11-03). Android tetap Kotlin/Jetpack Compose, Windows tetap C++ native. Tidak ada perubahan package/signing/port.

## Decision
Desain akhir mengutamakan panel kerja fungsional setelah Han menolak arah editorial: latar terang, forest/ink, judul ringkas, bobot huruf jelas, dan navbar ikon+label dengan indikator tab. Koneksi berisi kesiapan/tindakan berikutnya; Pengaturan berisi izin berbagi/perangkat; Bantuan berisi aktivasi dan diagnostik terbuka sesuai kebutuhan. State tetap bersumber dari service/Starter/Link, bukan status kosmetik. Penerimaan visual Han masih terbuka.

Gunakan aset font Outfit untuk display dan Manrope untuk body, diambil dari repositori resmi google/fonts. Keduanya SIL OFL1.1; font tidak diubah, lisensi lengkap disertakan dalam repo dan APK assets/licenses, atribusi di NOTICE. Ini aset statis tambahan sekitar270KiB, bukan runtime/UI library baru. Komponen dan ilustrasi ditulis sendiri di Compose; tidak ada React, WebView, CDN, atau font jaringan saat aplikasi berjalan.

## Consequences
UI mobile mendapat tata huruf yang konsisten dan dapat bekerja offline. Tema aplikasi sengaja terang pada irisan ini; tidak mengubah tema sistem HP. Aset font harus dipertahankan bersama lisensinya saat distribusi. Perubahan hanya UI/status, kecuali perbaikan attribution audio yang dicatat terpisah di measurements. Belum berarti penerimaan desain Han, audio terdengar, atau M9 selesai; lakukan pemeriksaan visual, navigasi, skala teks, dan perangkat nyata.
