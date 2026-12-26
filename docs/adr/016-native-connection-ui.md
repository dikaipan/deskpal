# ADR-016 — Alur aplikasi Windows dan UI Android

## Context
Han meminta mendahulukan aplikasi Windows dan perbaikan UI Lelana pada2026-11-03, lalu menegaskan Windows tetap C++ native dengan UI modern dan konsisten dengan Android. Ini persetujuan mendahulukan irisan UI yang sebelumnya Phase2, bukan menerima M9. Kotlin/Compose tetap digunakan untuk Android.

## Decision
- Windows tetap C++20/Win32, tanpa web/JVM/Compose Desktop/dependensi baru. Executable memakai subsystem Windows sehingga peluncuran normal tidak membuka terminal.
- Tanpa argumen, tampilkan pemilih perangkat: DNS-SD di worker, perangkat tersimpan, alamat manual, opsi audio/fullscreen/FPS, dan pairing ulang eksplisit. Sesudah desktop ditutup atau koneksi gagal, kembali ke layar awal. Opsi CLI pengujian tetap dapat digunakan melalui argumen dan redirect log.
- Nama/status discovery tidak membuktikan identitas. Pilihan perangkat tersimpan mengikat fingerprint penuh pada TLS; memilih HP lain pada alamat bersama wajib ditolak. Pairing ulang tetap meminta perbandingan kode; tidak menghapus trust atau mengizinkan koneksi plain.
- Android menampilkan Hubungkan/Pengaturan/Bantuan, status kesiapan dan langkah berikutnya, panduan Starter bernomor, serta tautan pengaturan izin. UID/pid/hidden API dan mode debug berada di Bantuan. Opsi berbagi tidak diaktifkan ulang secara diam-diam; callback dan protokol tetap sama.
- Palet hijau gelap dan latar terang, Segoe UI Windows/Material3 Android, mendahulukan keterbacaan dan kontrol native. Tidak mengubah pipeline video/input atau memigrasikan UI desktop Android pada tahap ini.

## Consequences
Ini irisan UI awal, bukan seluruh Phase2. Pengaturan Windows belum dipersistenkan antar peluncuran; discovery dapat diblokir jaringan dan alamat manual tetap diperlukan. Desktop masih memakai judul/menu lama untuk status sesi. Installer unsigned/code signing dan matriks M9 tetap terbuka. Uji UI nyata, penolakan identitas berbeda pada alamat bersama, dan penutupan saat discovery diperlukan sebelum klaim alur siap dipakai.

## Catatan 2026-12-21
ADR-018 (Accepted) memindahkan client Windows ke Rust dengan crate `windows`. Alur UI di ADR ini tetap menjadi acuan paritas R5; larangan dependensi baru untuk client digantikan daftar crate di ADR-018.
