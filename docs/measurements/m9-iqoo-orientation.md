# iQOO M9 — portrait, nama, dan baseline

2026-11-03. iQOO I2401 (vivo), Android16/API36, ROM PD2408GF_EX_A_16.1.24.1.W20. APK debug0.9.0-m9/21 sebelum, /22 sesudah; client Windows MSVC Release/runtime statis yang sama. Tidak ada kode video/input Windows diubah. ADR-015.

## Penerimaan awal
- Upgrade in-place18→21 sukses. Han melakukan pairing Starter; log terhubung UID2000 pid8123, probe hiddenApiErrors0. Ini bukan bukti semua wrapper termasuk audio kompatibel.
- Pairing TLS USB dengan iQOO terkonfirmasi, dipercaya oleh HP. Trust lama fingerprint iQOO bernama Redmi Pad2 diperbarui oleh protokol pairing menjadi I2401. Han mengonfirmasi nama berubah; reconnect berikutnya tanpa --pair diterima dan tidak mencetak kode pairing.
- Sesi desktop pertama180,1s berakhir normal;2000frame/11,1fps rata-rata mencakup layar statis, **bukan uji FPS bergerak**. Tidak mengklaim wallpaper/taskbar dan semua app lolos hanya dari jawaban nama.

## Bug rotasi dan perbaikan
Han mengirim gambar BCA mobile menyamping saat mode tablet. Target debug PortraitTestActivity milik Lelana (portrait/non-resizable, tanpa data bank) mereproduksi di APK21: display60 rotation3, logical1080×1920, Surface/encoder1920×1080. Flag ROTATES_WITH_CONTENT membolehkan output berputar, sementara wire/client/input tetap landscape.

Uji `wm fixed-to-user-rotation -d 60 enabled` mengembalikan logical1920×1080/rotation0 tanpa mengubah display0. Implementasi APK22 mengunci user rotation0 + fixed enabled sebelum launch, memverifikasi baca balik. Starter mengganti daemon21→22 (pid15726), APK22 terpasang. Display61/62 terukur rotation0, view app608×1080. Visual Windows lewat computer-use menampilkan teks ATAS/BAWAH tegak, ruang kosong kiri/kanan. Satu klik pada tombol di koordinat tampil menghasilkan penghitung1 dan log LelanaPortraitTest display62. Pengaturan display0 tetap `lock 0`, fixed `default`. App perbankan tidak dioperasikan otomatis; hasil aplikasi nyata menunggu Han.

Log: `logs/m9/orientation-before-20261103-011633.log`, `orientation-after-*`, `orientation-usb-after-*`, logcat LelanaPortraitTest/LelanaLinkSession. Source test hanya source set debug; tidak dikemas Release Android.

## USB sebelum perbaikan (APK21)
Probe100, 0hilang, 2321frame/39,5s =58,8fps. Latency klik→decoded p50 98,0ms, p95 109,7ms, p99 128,3ms, maks129,9ms; klik→host draw p50 15,0ms.39baris statistik:3baris decoded<55fps, rata-rata RTT1,59ms, decode0,57ms, umur frame21,02ms. Data di `logs/m9/iqoo-usb-probe-20261103-011124.csv`, `.log`, `latency-20261103-011204.csv`. Ini USB, bukan hasil Wi-Fi5GHz. p95 masih di atas target80ms.

Health log `health-iqoo-usb-desktop-20261103-010906.csv`:6sampel0,18–51,08s, USBcharging, baterai30→31%, sensor38,6→38,5°C, thermal2/moderate. Log sesi menunjukkan8→6Mbps saat moderate. Tidak mengklaim battery drain atau recovery thermal30detik teruji. Preflight sebelumnya28%/39,2°C; bukan baseline terkontrol.

## Gap audio dan jaringan
Audio client berulang gagal `UnsupportedOperationException: Cannot create AudioRecord`; desktop/video tetap aktif. Izin shell RECORD_AUDIO/CAPTURE_AUDIO_OUTPUT/CAPTURE_MEDIA_OUTPUT granted. Tidak cukup bukti untuk menyimpulkan akar penyebab atau menyebut ROM pasti tidak mendukung. Belum mengubah implementasi audio berdasarkan dugaan. Langkah berikut: isolasi constructor/attribution AudioRecord pada proses shell, lalu uji capture/encoder/AV nyata. Tidak menangkap mikrofon sebagai fallback.

Awalnya Wi-Fi laptop192.168.x.x/5GHz dan HP192.168.x.x/2,4GHz tak terjangkau. Han menyamakan jaringan; ping kemudian berhasil dan sesi TLS Wi-Fi masuk, tanpa pairing ulang. Sesi APK22 display61 kemudian heartbeat loss dan percobaan ulang WSA10060; ping berikutnya2/2 timeout. Pengamatan terakhir masih SSID sama, BSSID band berbeda (HP2,4GHz2462MHz, laptop5GHzkanal161). Ini korelasi dan mirip temuan router M3, belum membuktikan sebab pasti. Discovery tetap kosong. Tidak mengubah firewall/router/band otomatis.

Retry dibatalkan lewat jendela recovery; sesi grace tetap ada dan koneksi baru non-resume ditolak busy. Sesi uji dibersihkan dengan force-stop/reopen Lelana (data pairing dipertahankan), lalu USB diterima. Ini **bukan hasil resume10detik**; jangan menandai DoD tersebut lolos.

## USB sesudah perbaikan (APK22)
Probe100/0hilang:2345frame/39,5s =59,4fps. Klik→decoded p50 97,7ms, p95 106,6ms, p99 108,3ms, maksimum115,1ms; klik→host draw p50 14,3ms. Log/CSV `logs/m9/iqoo-usb-probe-v22-20261103-012407.*`, `latency-20261103-012449.csv`. Awal uji sensor37,3°C, baterai40%, thermal1/light; pengisian USB tetap berlangsung.

| Metrik USB | APK21 sebelum | APK22 sesudah |
|---|---:|---:|
| Probe diterima/hilang | 100/0 | 100/0 |
| FPS bergerak rata-rata | 58,8 | 59,4 |
| Klik→decoded p50 ms | 98,0 | 97,7 |
| Klik→decoded p95 ms | 109,7 | 106,6 |
| Klik→decoded p99 ms | 128,3 | 108,3 |

Ini satu run per build, kondisi thermal berbeda; tidak mengklaim perbaikan latency kausal. Perbaikan orientasi terbukti pada target debug dan satu klik. Kriteria latency80ms tetap belum tercapai, Wi-Fi5GHz/2jam belum diuji. Build APK22 dan JVM m7Checks/m8Checks/m9Checks lulus. Windows tidak diubah; CTest4/4 Release sebelumnya tetap bukti yang tersedia.

## Verifikasi Manual Han
Buka aplikasi yang tadi menyamping dari desktop terbaru, ulangi mode tablet/fullscreen dan klik menu nontransaksi. Isi harus tegak; ruang kosong samping untuk app portrait diperbolehkan. Konfirmasi hasil aplikasi nyata. Sambungkan kedua perangkat ke jaringan/band yang saling meneruskan, lalu lakukan resume10detik sesuai m9.md. Audio, clipboard/file,2jam/3merek, signing, dan installer interaktif tetap terbuka.
