# ADR-027 — Mode USB di klien Windows dan pilihan Desktop/Mirror dari laptop

Status: Accepted (Han, 2026-12-26). Melengkapi ADR-021.

## Keputusan

- **USB memakai adb yang sudah terpasang.** Klien mencari `adb.exe` (PATH, Android SDK, winget), menampilkan HP di kabel, lalu meneruskan port control/video/audio dengan `adb forward tcp:0` dan menyambung ke `127.0.0.1`. TLS, sidik jari, dan pairing sama seperti lewat Wi-Fi. Terusan dilepas sesudah sesi dan dipasang lagi saat memulihkan sambungan.
- **Desktop diaktifkan lewat kabel.** Untuk mode Desktop klien menjalankan proses privileged di HP dengan `adb shell app_process`, perintah yang sama dengan Deskpal Starter (ADR-004), tanpa Wi-Fi. Tidak ada izin tambahan yang diberikan.
- **adb tidak dibawa** dalam pemasang: tidak menambah dependensi dan tidak mendistribusikan ulang biner Google. Bila tidak ada, aplikasi menawarkan memasangnya lewat winget; pengguna menyetujui sendiri.
- **Mode diminta laptop** lewat bit flags HELLO (bit2 Desktop, bit3 Cermin), hanya untuk sesi itu. Pilihan yang tersimpan di HP tidak diubah. HP versi lama mengabaikan bit ini.

## Akibatnya

Mode USB memerlukan USB debugging di HP dan adb di laptop. Pilihan mode di laptop memerlukan Deskpal di HP 0.11.0 atau lebih baru. Pilihan tab dan mode diingat di `%LOCALAPPDATA%\Deskpal\picker.txt`.
