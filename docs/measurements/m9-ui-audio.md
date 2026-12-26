# iQOO — UI, audio, notifikasi, jaringan

Tanggal2026-11-03, iQOO I2401/vivo, Android16/API36 PD2408GF_EX_A_16.1.24.1.W20. Windows MSVC Release x64/runtime statis. Ini lanjutan m9-iqoo-orientation.md; bukan penerimaan seluruh Phase1.

## Audio: kegagalan dan bukti perbaikan
`RemoteSubmix.open` memakai ContextImpl dari `systemMain` lalu createPackageContext(com.android.shell). Probe shell asli mencetak `uid=2000 context package=com.android.shell op=android attribution=2000/android`, kemudian UnsupportedOperationException Cannot create AudioRecord. Izin RECORD_AUDIO/CAPTURE_AUDIO_OUTPUT/CAPTURE_MEDIA_OUTPUT shell sudah granted.

Pembungkus ShellContext yang sudah dimiliki Lelana diterapkan pada context audio. Probe sesudahnya: `rawOp=android wrappedOp=com.android.shell attribution=2000/com.android.shell`, `REMOTE_SUBMIX initialized state=1 recording=3`. Satu perubahan attribution membedakan hasil A/B pada perangkat yang sama. Probe hanya source8, tidak membuat file rekaman, tidak memakai mikrofon. Log `logs/m9/iqoo-audio-probe.txt` dan `iqoo-audio-probe-fixed.txt`.

Uji sesi nyata awal masih ditolak karena sakelar audio di HP nonaktif (dialog Info client memastikan “Audio dinonaktifkan di HP”). Han mengaktifkannya. Pada APK27 melalui TLS USB, target AudioTestActivity menghasilkan nada media sintetis satu detik; client menampilkan Audio laptop aktif. Han menjawab **“Laptop saja”** untuk lokasi suara. Ini bukti capture→Opus→TLS→MFT→WASAPI/routing dasar nyata, bukan decoder hening saja. Log sesi `logs/m9/audio-v27-*`; LelanaAudioTest mencatat tombol nada dipicu. Tidak menyimpulkan A/V<150ms atau YouTube panjang lolos. Pengukuran FPS/latency sebelum dan saat audio aktif tetap terbuka.

## Windows GUI
Tanpa argumen tampil hub native tanpa terminal: discovery off-main-thread, perangkat tersimpan, IP manual, pilihan audio/fullscreen/FPS, pairing ulang eksplisit. Nama hasil discovery belum dianggap identitas terverifikasi. Tes nyata memilih Redmi tersimpan pada localhost yang sedang forward ke iQOO: **ditolak**, pesan “Identitas HP berbeda dari perangkat yang dipilih. Koneksi ditolak.” Trust tidak diubah. Normal masuk desktop dan kembali hub setelah X Windows juga diuji.

CTest4/4 Release dan package gates ekstraksi/hash/plain rejection lulus. Uji pertama resume gagal karena port47800/47801 digunakan adb forward, bukan regresi produk; setelah forward uji dilepas, lulus. Revisi terakhir memindahkan error koneksi GUI ke hub dengan petunjuk yang dapat dipahami. Hasil terakhir build/paket dan manual inline-error harus dicatat setelah run final; jangan mengklaim lulus berdasarkan run sebelum revisi.

Run final revisi inline-error: CTest4/4 lulus20,96s dan seluruh gate package lulus. Installer SHA256 `05e010772e5e27c2014beb562faa024fbac148cc534f04e59caacd4b4ea30098`. Uji GUI nyata ke192.168.x.x saat tidak terjangkau kembali ke hub tanpa dialog raw, menampilkan “HP belum terjangkau. Periksa alamat dan koneksi jaringan, lalu coba lagi. Lihat juga kesiapan koneksi pada HP.” README output diperbarui setelah paket selesai. Installer interaktif/laptop kedua belum diuji.

## Desain mobile
Han menolak UI23 dan desain editorial27; keluhan spesifik navbar, teks terlalu tipis dan desain terasa dipaksakan. Font variable awal tidak menyetel axis wght, sehingga tampil pada bobot minimum. APK29 menetapkan Outfit600, Manrope400/600, body sekunder≥14sp, kontras lebih tinggi, judul fungsional dan navbar ikon+label/indikator tab. Screenshot lokal `logs/m9/lelana-ui29.png` menunjukkan teks dan navbar Bantuan sesudah perbaikan. Ini inspeksi implementasi, **belum persetujuan desain Han**. Tab Koneksi/Pengaturan/Bantuan mempertahankan callback/izin; state scroll dipisah. OFL/font tercatat NOTICE/ADR017.

## Notifikasi
Bug ditemukan: HostService memakai teks resource menunggu laptop secara statis, tanpa subscription LinkState. Source APK30 menambahkan observer lifecycle service untuk waiting/connected/recovering/starter/stopped/failed/insecure, distinct dan onlyAlertOnce. Boolean recovering berada di model presentasi; wire tidak berubah. JVM m9Checks lulus termasuk transisi. APK30 kemudian berhasil dipasang saat USB kembali, tetapi live waiting→connected belum diuji: USB hilang lagi sebelum forward/test dan Wi-Fi belum terjangkau. Jangan menandai notifikasi terverifikasi di HP.

## Jaringan dan pemulihan setting
TCP192.168.x.x:47800 timeout/WSA10060; mDNS ADB dan Lelana kadang kosong. Han menyetujui uji sementara preferred-band2,4GHz dengan pemulihan5GHz. Script admin memeriksa nilai awal2, mengubah1, melakukan koneksi TCP bounded, lalu finally mengembalikan2. Log `logs/m9/wifi-band-test-20261103-021907.json`: before false, actual test masih5GHz, sameBandReachable false, registry restored true. **Tidak ada uji aktual2,4GHz yang valid**, sehingga tidak membuktikan sebab antarband.

Sesudah reinitialisasi adaptor Windows memilih WiFi-Lain, bukan SSID awal WiFi-Uji. Permintaan netsh kembali ke profil awal diterima tetapi WLAN event8002 pada02:23:09 menyebut “The specific network is not available”; event8001 berikutnya auto-connect WiFi-Lain. Driver preference sudah kembali ke nilai awal, tetapi **jaringan aktif belum kembali karena SSID awal tidak tersedia**. Tidak mengubah sandi/profilepriority/router/firewall. Menunggu IP:port Wireless debugging dan SSID HP dari Han untuk langkah berikutnya.

Update pemeriksaan langsung: SSID laptop kemudian kembali WiFi-Uji/5GHz; HP dibaca langsung melalui USB pada SSID sama/2,4GHz. Halaman Wireless debugging menampilkan192.168.x.x:44847. Direct adb connect timeout10060, HP ping laptop192.168.x.x gagal2/2, ss HP menunjukkan44847 dan47800/1/2 listening wildcard. Ini memperkuat masalah keterjangkauan yang tidak terbatas pada aplikasi Lelana, tetapi belum membuktikan penyebab router/firewall/antarband. Uji band ulang dengan restart adaptor eksplisit masih menunggu UAC; tidak ada hasil baru yang boleh diklaim.

Hasil uji ulang terakhir: UAC dibatalkan, script tidak pernah berjalan, tidak ada report baru. Proses yang menunggu telah selesai; preferensi tidak diubah lagi. JSON02:19 yang tercetak di akhir wrapper adalah file lama, bukan uji kedua. Jangan mengulang elevasi diam-diam atau menyebut hipotesis antarband terbukti.

## Manual yang tersisa
Penerimaan UI Han pada APK29/terbaru; pasang APK30 via wireless saat endpoint tersedia; verifikasi notifikasi saat connect/close/recovery; uji YouTube/audio stop-restart/AVsync dan angka FPS; koneksi Wi-Fi stabil + resume10detik; installer interaktif/laptop kedua/signing. M9 tetap terbuka.

## Koneksi USB untuk dipakai Han — 2026-11-03 13:25 WIB
- Han meminta baseline koneksi diperiksa, lalu meminta langsung menjalankan melalui ADB. Laptop LAPTOP-UJI, IPv4 192.168.x.x, gateway192.168.x.x, internet TCP443 berhasil. iQOO USBSERIAL_HP tersedia, tetapi `cmd wifi status` menyebut tidak tersambung; Settings menampilkan LAPTOP-UJI password incorrect. IP192.168.x.x/port44847 adalah endpoint lama, jangan dipakai sebagai bukti kondisi sekarang. Tidak mengubah sandi, adaptor/band, firewall atau router.
- Forward USB lokal47800/47801/47802 dibuat dan dipertahankan. Jendela GUI yang sudah terbuka PID10764 kemudian terhubung: judul `LELANA — I2401 · Keyboard ke HP · Audio laptop aktif`; UI HP `Laptop terhubung` / `Workspace terhubung`. Sesi dibiarkan terbuka untuk Han. Percobaan client kedua PID16144 gagal TLS dan keluar; log usb-client-20261103-132414 bukan sesi yang berhasil. Buka Android activity yang benar: com.laksa.lelana/.ui.MainActivity.
- Ini bukti koneksi USB nyata, bukan penerimaan wireless atau uji nada baru. Notifikasi live belum terbaca/terverifikasi; M9 tetap terbuka. Jangan menjalankan CTest yang memakai47800/47801 selama forward/sesi Han aktif.
