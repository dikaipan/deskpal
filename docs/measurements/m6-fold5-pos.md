# Uji tata letak POS pada layar virtual Fold5 (M6)

Tanggal: 2026-10-01. Perangkat Samsung Galaxy Z Fold5, Android 16 / One UI 8.5. Aplikasi `hcs.hitachi.pos` versionCode 78. Lelana Link TLS, video 1920×1080, 60 fps; task POS freeform di display virtual 11.

| Kondisi | DPI | Lebar konfigurasi app | Bounds task | Pengamatan |
|---|---:|---:|---|---|
| Sebelum | 160 | 1912 dp | (4,4)–(1916,1024) | Gambar Han: judul/tanggal bertumpuk, label tombol terpecah per huruf, beberapa tombol terpotong. |
| Uji sementara | 288 | 1062 dp | (4,4)–(1916,983) | Tangkapan live client mode jendela: label Customer/Order dan tombol Print/Save/Pay tersusun normal; logo kiri masih terpotong di batas jendela. Layar penuh dan aplikasi lain menunggu penilaian Han. |

Perubahan dilakukan dengan `adb shell wm density 288 -d 11`. Ini override sementara pada display sesi, belum perubahan kode/default. Nilai sebelum berasal dari `TaskDebugReceiver` dan `dumpsys activity`; nilai sesudah dari `wm density -d 11` dan konfigurasi task. Tidak ada klaim perubahan latensi input atau video.
