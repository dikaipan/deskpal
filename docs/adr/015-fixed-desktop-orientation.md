# ADR-015 — Orientasi desktop tetap

## Context
Han melaporkan beberapa aplikasi portrait tampil menyamping dalam mode tablet/fullscreen (iQOO, 2026-11-03). Target portrait non-resizable milik Lelana mereproduksi masalah pada APK21: logical display60 berotasi3 dengan ukuran1080×1920, sementara encoder/HELLO/client tetap1920×1080. Memutar video saja atau melepas ROTATES_WITH_CONTENT saja tidak menjamin koordinat input benar.

## Decision
- Display virtual Lelana memakai orientasi pengguna0 yang tetap: `wm user-rotation -d ID lock 0` dan `wm fixed-to-user-rotation -d ID enabled`. Wrapper di privileged, ID wajib>0, timeout dan baca balik. Terapkan sebelum desktop/app diluncurkan; jangan mengubah display0 atau setting global HP.
- Pertahankan ukuran encoder dan input1920×1080 serta flag display yang lain. Android menangani kompatibilitas/letterbox aplikasi portrait; tidak menjanjikan layout tablet untuk app yang tidak mendukungnya.
- Jika ROM tidak menyediakan interface per-display atau baca balik tidak cocok, lepaskan display dan kembalikan error jelas. Jangan diam-diam mengubah orientasi HP atau menghasilkan video yang koordinat inputnya berbeda.
- Target PortraitTestActivity hanya berada di source set debug: portrait, non-resizable, teks arah dan tombol penghitung, tanpa data aplikasi lain. Daemon diperbarui melalui versionCode22. Tidak ada dependensi baru.

## Consequences
UI portrait dapat memiliki ruang kosong samping; itu perilaku kompatibilitas yang diharapkan. Interface WindowManager ini wajib diverifikasi per versi/ROM; belum dianggap mendukung semua API30–36. Empat command per pembuatan display menambah waktu startup, bukan per-frame. Perubahan menyentuh konfigurasi display: ulangi probe FPS/latency, input target portrait, dan regresi desktop. BCA/mobile app nyata tetap menunggu Han; tidak mengoperasikan rekening untuk uji.
