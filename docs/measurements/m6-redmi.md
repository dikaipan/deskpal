# Pengukuran Redmi Pad 2 — navigasi dan input (M6)

Tanggal: 2026-09-30. Perangkat `25040RP0AG`, Android 16, HyperOS 3.0. Layar virtual 1920×1080, sesi terbaru 288 dpi.

| Pemeriksaan | Sebelum | Sesudah | Metode |
|---|---:|---:|---|
| Jarak rel navigasi dari bingkai video Windows | rel sebelumnya menutup video | 5 px di luar bingkai | `GetWindowRect`: video kanan x=1060, rel kiri x=1065 pada client aktif |
| Ukuran area render video | 1280×720 dp awal | 1180×720 dp awal | ukuran client saat dibuat; seluruh 1920×1080 tetap dirender berskala |
| Latensi gerak task `resizeTask` | belum ada jalur Alt+tarik | menunggu uji manual Han | log `LelanaLinkInput` mencatat `moves` dan `avg_resize_ms` saat tombol dilepas |

Rel baru tidak mengubah format paket video atau frekuensi input. Pengukuran latensi input sesudah drag memerlukan gerakan manual di Redmi; jangan mengisi angka perkiraan.

## Back berulang (2026-09-30)

| Pengamatan | Sebelum perbaikan | Sesudah perbaikan |
|---|---|---|
| Aplikasi terakhir ditutup dengan Back | 23:18:34.154 `com.twitter.android` selesai | Belum diuji di perangkat |
| Desktop ditutup oleh Back berikutnya | 23:18:34.260 `DesktopActivity` selesai (`app-request`), selisih 106 ms; video hitam | Target: desktop tetap hidup setelah 3 Back tambahan |
| Build / pemasangan | Build lama berjalan di Redmi | `:app:assembleDebug` berhasil; pemasangan ditolak Redmi (`INSTALL_FAILED_USER_RESTRICTED`) |

Sumber angka: `adb logcat -d -b events` pada Redmi Pad 2, display virtual 12. Ini pengukuran urutan event input, bukan pengukuran latensi input. Belum ada hasil sesudah pemasangan; jangan menyimpulkan bug sudah hilang di perangkat.

## Uji pembanding Fold5 (2026-10-01)

APK perbaikan dipasang pada Fold5 Android 16 lewat USB; sesi debug Lelana Link 1920×1080 @ 160 dpi berjalan pada display virtual 1. Tombol Back dikirim melalui rel client Windows. Satu Back menutup `InputTestActivity`; tiga Back berikutnya tidak menutup `DesktopActivity` (task 4656), yang tetap menjadi aktivitas aktif dan jendela fokus. Tidak ada `wm_finish_activity` untuk desktop dalam log event setelah uji. Hasil visual di laptop menunggu Han; hasil ini belum membuktikan perbaikan pada Redmi/HyperOS.
