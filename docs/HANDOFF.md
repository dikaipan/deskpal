## Koneksi USB untuk dipakai Han — 2026-11-03 13:25 WIB
- Han meminta baseline koneksi diperiksa, lalu meminta langsung menjalankan melalui ADB. Laptop LAPTOP-UJI, IPv4 192.168.x.x, gateway192.168.x.x, internet TCP443 berhasil. iQOO USBSERIAL_HP tersedia, tetapi `cmd wifi status` menyebut tidak tersambung; Settings menampilkan LAPTOP-UJI password incorrect. IP192.168.x.x/port44847 adalah endpoint lama, jangan dipakai sebagai bukti kondisi sekarang. Tidak mengubah sandi, adaptor/band, firewall atau router.
- Forward USB lokal47800/47801/47802 dibuat dan dipertahankan. Jendela GUI yang sudah terbuka PID10764 kemudian terhubung: judul `LELANA — I2401 · Keyboard ke HP · Audio laptop aktif`; UI HP `Laptop terhubung` / `Workspace terhubung`. Sesi dibiarkan terbuka untuk Han. Percobaan client kedua PID16144 gagal TLS dan keluar; log usb-client-20261103-132414 bukan sesi yang berhasil. Buka Android activity yang benar: com.laksa.lelana/.ui.MainActivity.
- Ini bukti koneksi USB nyata, bukan penerimaan wireless atau uji nada baru. Notifikasi live belum terbaca/terverifikasi; M9 tetap terbuka. Jangan menjalankan CTest yang memakai47800/47801 selama forward/sesi Han aktif.

# HANDOFF — sesi berikutnya

## PALING BARU — UI, audio, dan Wireless debugging (2026-11-03)
- **Pending UAC sudah selesai, tidak ada tes admin tertunda.** Exec session31574 berakhir dengan “operation was canceled by the user”; tidak ada child/script/report baru. Jangan menafsirkan JSON02:19 yang tercetak ulang sebagai hasil uji kedua. Uji restart band tidak berjalan, jangan retry elevasi tanpa instruksi baru. Preferensi tetap nilai2/prefer5GHz. Endpoint Wireless debugging sudah diperiksa sendiri dan timeout; bagian selanjutnya buntu pada keterjangkauan jaringan/admin, bukan kekurangan alamat dari Han.
- Lanjutan permintaan Han “cek saja sendiri”: USB kembali sebentar, **APK30 berhasil dipasang** (dumpsys versionCode30 dikonfirmasi). Buka DevOptions via ACTION_APPLICATION_DEVELOPMENT_SETTINGS, UI kini Wireless debugging: **192.168.x.x:44847**, enabled1. ADB connect ke port ini timeout10060. ss pada HP menunjukkan44847 dan47800/1/2 listening wildcard (ada warning netlink permission, tetapi daftar listen tersedia). HP ping192.168.x.x gagal2/2. Kedua SSID WiFi-Uji; HP2,4GHz, laptop5GHz. Jadi endpoint sudah diketahui sendiri, jangan minta Han screenshot lagi.
- Uji notifikasi live USB **batal sebelum connect** karena device hilang lagi saat forward dipasang. Client diagnostik PID24924 yang terlanjur terbuka dihentikan, bukan sesi pengguna; jangan mencatat waiting→connected sebagai pass. Current UI/state tests JVM lulus, perbaikan live menunggu jalur perangkat yang stabil.
- Script uji band diperbarui dengan -NoRestart + Restart-NetAdapter eksplisit dan pemulihan SSID awal, karena preferensi pertama tidak memindahkan actualband. Pengulangan tetap dalam izin Han untuk uji sementara lalu restore. Proses exec session31574 menunggu UAC; belum ada report baru/child test berjalan. Han sudah ditanya apakah dialog muncul/Ya/batal. **Selesaikan atau batalkan pending test sebelum meninggalkan sesi agar perubahan jaringan tidak terjadi terlambat.** Preferensi saat menunggu masih2/5GHz. Jangan mengotomasi UAC.
- Pemeriksaan berikutnya setelah Han mengatakan masih gagal: laptop kini **sudah kembali SSID WiFi-Uji/5GHz** (BSSID-disamarkan), jadi catatan WiFi-Lain di bawah adalah keadaan sebelumnya. ADB devices dan mDNS tetap kosong, TCP192.168.x.x:47800 timeout2s. IP:port Wireless debugging HP belum diberikan; minta tangkapan halaman utama Debugging nirkabel agar endpoint aktual diketahui. APK30 tetap belum terpasang; jangan mengulang penebakan port atau menyimpulkan TLS gagal dari timeout TCP.
- **Hasil final Windows**: build Release-ui, CTest4/4 lulus20,96s, semua package gates lulus. Installer SHA25605e010772e5e27c2014beb562faa024fbac148cc534f04e59caacd4b4ea30098. Manual inline-timeout di GUI benar kembali hub dengan pesan “HP belum terjangkau...”, tanpa dialog raw. Hub terbaru dibiarkan terbuka. README paket sudah disamakan dengan docs/windows-distribution.md.
- **Blocker terkini**: USB ADB kosong, mDNS kosong. Pertanyaan IP:port Wireless debugging + SSID HP sudah dikirim, belum ada jawabannya. Laptop saat ini WiFi-Lain/5GHz; original SSID WiFi-Uji gagal tersedia (WLAN8002), preferred band tetap sudah restored ke registry2. Jangan melakukan portscan/ubah profilepriority/router/password. Lanjut `adb connect IP:CONNECT_PORT` hanya setelah endpoint diketahui; bila perlu pairing laptop, minta IP:pairingPort/kode dari dialog HP, berbeda dari connectPort. ADB tetap alat dev, bukan produk.
- Han meminta Windows app + perbaikan UI; menegaskan tetap C++ native, lalu secara eksplisit memakai skill frontend-design untuk mobile. **Jangan menafsirkan sebagai Kotlin Windows atau web client.** Han menolak beberapa desain awal sebagai generik/dipaksakan; terakhir mengeluhkan navbar/font tak terbaca. APK29 sudah terpasang: font variable axis diperbaiki (Outfit600, Manrope400/600), teks sekunder≥14sp, judul fungsional, navbar ikon+label, state scroll terpisah. **Belum ada penerimaan UI Han**. Screenshot lokal logs/m9/lelana-ui29.png; jangan memasukkan screenshot lockscreen/user media ke repo.
- Windows GUI subsystem wWinMain tanpa console; source ui/ConnectionWindow.cpp memuat daftar/discovery worker/input manual/opsi audio-fullscreen-FPS/pairing ulang. app kembali ke hub setelah sesi. Build di `windows-client/build/Release-ui` agar tidak menabrak client lama. `package.ps1` menghasilkan installer unsigned pada out/0.9.0-m9 seperti sebelumnya. CTest4/4 + gate insecure/extract/hash lulus sebelum revisi inline-error; build akhir revisi itu sedang/baru dijalankan, lihat hasil terakhir. Native tests resume memakai47800/47801 sehingga jangan biarkan adb forward pada port itu saat CTest.
- GUI mem-pin fingerprint HP tersimpan yang dipilih walau alamat sama. Uji nyata memilih Redmi (lastHost127.0.0.1) pada forward iQOO menghasilkan “Identitas HP berbeda ... ditolak”, tanpa mengganti trust. Sesi normal GUI→desktop→kembali hub juga terlihat nyata. CUA kadang gagal geometry ketika window tertutup/minimized/occluded; gunakan aktivasi dan observasi baru, jangan PS UIAutomation atau SendInput sembarang. Alt+F4 saat grab bisa masuk Android; gunakan X Windows.
- **Audio diperbaiki dan nada sintetis dikonfirmasi Han “Laptop saja”.** RemoteSubmix sebelumnya raw context package shell tetapi opPackageName/attribution `android` untuk UID2000. Pakai existing ShellContext agar op/attribution com.android.shell. Probe shell A/B gagal→STATE_INITIALIZED/RECORDING; client nyata Audio laptop aktif. Ada fase gagal karena sakelar HP dimatikan; Han menyalakannya. Jangan mengubah pilihan berbagi Han diam-diam. Probe debug `privileged/src/debug/.../AudioCaptureProbe.kt`, target AudioTestActivity hanya debug, tidak mengambil mic/media pribadi. A/V sync/performa audio/YouTube panjang **belum lulus**.
- Current source **APK30** (versionName0.9.0-m9): HostService sekarang collect combine(LinkState, PrivilegedStatus), distinct notification state; LinkState.Listening.recovering boolean baru hanya presentasi, tidak mengubah wire. Resource waiting/connected/recovery/starter/stopped/failed/insecure. m9Checks transisi lulus; **APK30 belum terpasang**. Terakhir sukses install APK29. ADB USB serialSERIAL_HP tiba-tiba hilang. Han meminta **gunakan Wi-Fi debug**. `adb mdns services` kosong; sudah ditanya IP:port connect dari halaman utama Debugging nirkabel + nama Wi-Fi HP, tunggu jawabannya. Jangan scan ribuan port atau menganggap port Lelana sama dengan port ADB.
- Network: sebelum uji laptop5GHz/WiFi-Uji, HP2,4GHz/IP192.168.x.x; Lelana TCP47800 timeout. Han menyetujui uji sementara preferred-band laptop2,4 lalu restore. Script `tools/scripts/m9-wifi-band-test.ps1` perlu admin, dijalankan RunAs/UAC Han. Hasil logs/m9/wifi-band-test-20261103-021907.json: registry prefer restored2 (5GHz), tetapi actual test tetap5GHz, unreachable. Setelah adapter restart Windows autoZ1; `netsh wlan connect name="WiFi-Uji"` diterima tetapi event8002 menyebut network unavailable, lalu autoZ1. Jadi **SSID awal belum bisa dipulihkan**, preferensi driver sudah dipulihkan. Tidak mengubah password/profilepriority/firewall/router. Jangan mengulang asumsi “pasti isolasi antarband”; saat ini network berbeda/tidak tersedia adalah bukti terkini.
- ADR-016 UI native, ADR-017 font/arah mobile. Font Outfit+Manrope dari Google Fonts, OFL lengkap docs/licenses dan Android assets/licenses, NOTICE ditambah. Tetap semua kode sendiri; font aset berlisensi, tanpa dependency runtime baru. Perbarui docs/STATUS dan measurements untuk hasil akhir; **M9 belum selesai**.

## Terbaru — portrait diperbaiki, gap M9 nyata (2026-11-03)
- Han menyelesaikan Starter di iQOO. UID2000/hiddenApiErrors0, TLS USB pairing dipercaya berhasil; nama lama Redmi Pad2 pada fingerprint iQOO diperbarui lewat --pair menjadi I2401. Han mengonfirmasi nama berubah. Reconnect tanpa pairing berhasil. Tetap jangan tutup M6/Phase1: negatif/revoke/discovery masih terbuka.
- Han mengirim gambar beberapa app menyamping dalam mode tablet. Reproduksi aman PortraitTestActivity debug: APK21 logical display rotation3/1080×1920 sementara encoder1920×1080. ADR-015 + `hidden/DesktopRotation`: wm user-rotation -d ID lock0 dan fixed-to-user-rotation -d ID enabled, baca balik, ID>0, timeout3s/command, release+error bila unsupported. Hanya display virtual; tidak memutar video saja karena input bisa salah.
- **APK22 0.9.0-m9 terpasang**, Starter otomatis mengganti daemon21→22. Display61/62 rotation0/logical1920×1080, app608×1080 tegak dengan letterbox; screenshot Windows dan satu klik computer-use ke tombol penghitung terbukti. Display0 tetap lock0/fixeddefault. Build Android + m7/m8/m9Checks lulus. PortraitTestActivity hanya src/debug, tanpa konten bank. Aplikasi bank nyata tetap perlu Han; jangan melakukan transaksi untuk uji.
- Pengukuran USB100probe: APK21 58,8fps/p95 109,7ms; APK22 59,4fps/p95 106,6ms. Target80ms **belum terpenuhi**. Kondisi thermal2→1 berbeda, jangan klaim speedup kausal. Bukti lengkap `docs/measurements/m9-iqoo-orientation.md`.
- Gap audio nyata: `UnsupportedOperationException: Cannot create AudioRecord`. Shell RECORD_AUDIO/CAPTURE_AUDIO_OUTPUT/CAPTURE_MEDIA_OUTPUT granted. Video tetap berjalan. Root cause belum terbukti; berikutnya isolasi constructor/attribution shell, bukan mengarang dukungan atau fallback mikrofon.
- Han menyamakan jaringan; Wi-Fi192.168.x.x sempat terjangkau/TLS tersambung, lalu heartbeatloss/WSA10060. Pengamatan terakhir HP2,4GHz/BSSID-disamarkan dan laptop5GHz/BSSID-disamarkan pada SSID sama; ping timeout/discoverykosong. Dugaan isolasi antarband mengacu bukti M3, belum kausal pasti. Jangan ubah router/band/firewall otomatis. Resume10detik belum teruji; saat recovery dibatalkan grace masih menahan sesi dan koneksi baru mendapat busy. Force-stop/reopen app dipakai hanya membersihkan sesi debug sebelum USB, bukan bukti resume.
- Gunakan tombol X Windows untuk menutup client saat grab aktif; Alt+F4 dapat diteruskan ke Android. Jangan Start-Process client interaktif dengan WindowStyle Hidden; gunakan Normal. Probe sudah selesai, desktop normal USB dibuka lagi untuk Han menguji app. Windows Release/installer tidak berubah, tetap kandidat unsigned.
- **M9 belum selesai.** Lanjutkan manual app portrait, Wi-Fi/resume, audio/clipboard/file dan matriks. Tidak ada commit; semua kode lama tetap untracked. Catatan di bawah adalah riwayat, status Starter belum paired/APK21 bukan keadaan terkini.

## iQOO tersambung — aktivasi tertunda (2026-11-03)
- Han menjawab USB siap. ADB mendeteksi I2401 serialSERIAL_HP, manufacturer vivo, Android16/API36, build PD2408GF_EX_A_16.1.24.1.W20. `adb install -r` APK21 sukses, MainActivity dibuka, versionName0.9.0-m9 dikonfirmasi. Data aplikasi tidak dihapus.
- Belum ada daemon. UI menunjukkan “HP belum dipasangkan (Debugging nirkabel)”, paired Starter false; setting adb_wifi_enabled0. Host/Link TLS berjalan, overlay appops allow. Han diminta menekan Mulai pairing dan memasukkan kode lewat notifikasi; tunggu hasilnya sebelum mengklaim Starter produk lolos. Jangan menggantikan uji Starter dengan bootstrap daemon via laptop.
- Wi-Fi HP192.168.x.x, TCP47800 dari laptop gagal; Release --list tidak menemukan HP. Koneksi USB TLS dapat dipakai untuk isolasi setelah Starter aktif, bukan bukti produk Wi-Fi. Port forward belum dibuat pada sesi ini.
- Trust store laptop masih memuat fingerprint prefix a59a1ee008ae73c2 (sama dengan UI iQOO) bernama Redmi Pad2. Ini data nama lama; sesudah Starter aktif lakukan pairing ulang `--pair`, Han membandingkan kode kedua layar, lalu verifikasi judul dan reconnect. Jangan diam-diam mengedit trust store untuk menyebut uji lulus.
- Baseline tanpa desktop: baterai28%, USB charging, sensor baterai39,2°C, thermal status2 (moderate). Belum ada ukuran FPS/latency. Discovery lokal di logs/m9/iqoo-discovery.txt. Tahap distribusi sebelumnya tetap tersedia, belum diterima manual.

## Lanjutan M9 — distribusi (2026-11-03)
- Instruksi Han: tuntaskan gap M9 bertahap, verifikasi iQOO dan siapkan distribusi. M9 tetap aktif dan belum selesai. ADB di sandbox gagal start; di luar sandbox `adb devices -l` berhasil tetapi kosong. Tidak ada pemasangan APK atau hasil uji iQOO pada sesi ini. Pertanyaan sambungkan USB/izin debugging telah dikirim ke Han.
- ADR-014: installer per-user C++ Win32 sendiri, resource client Release + NOTICE, shortcut Start Menu, uninstall HKCU/PowerShell bawaan Windows. Pairing tidak dihapus; tidak ada admin/autostart/firewall/ADB. Client masih console Phase1 saat dibuka via shortcut. Signing belum diputuskan dan tidak dibuat key baru.
- `windows-client/package.ps1` membangun Release + CTest dan memeriksa ekstraksi/hash/penolakan insecure/parser uninstall. Runtime MSVC statis; `build.ps1` kini menerima `-Tests` dan `-Setup` (Setup wajib Release), opsi development dimatikan pada Release. Artefak kandidat unsigned: `windows-client/out/0.9.0-m9/lelana-setup-0.9.0-m9-x64.exe`, checksum/NOTICE/README. Folder out diabaikan Git.
- Uji otomatis paket dan CTest4/4 lulus; belum menjalankan installer interaktif atau uninstall pada profil Han. Langkah manual ada di `docs/windows-distribution.md`. Tahap berikut: iQOO/APK21 dan matriks M6–M9 saat terdeteksi; Windows install/upgrade/uninstall dan laptop kedua; code signing tetap perlu keputusan Han. Jangan menyimpulkan siap rilis atau menerima performa dari uji loopback.

## Mulai chat baru di sini (Han, 2026-11-03)
- Han meminta melanjutkan pekerjaan di sesi chat baru. Baca PLAN.md, STATUS.md, dan bagian terbaru HANDOFF ini sebelum mengedit. Permintaan pindah chat tidak berarti hasil manual lolos atau Phase1 selesai.
- Tujuan pengguna yang belum tuntas: nama Xiaomi ketika memakai iQOO (perbaikan Windows sudah dibangun, verifikasi langsung belum), aplikasi Android lebih mudah digunakan, dan peluncuran Windows tanpa terminal. UI Windows lengkap tetap Phase2; M9 masih memiliki gap installer serta penerimaan perangkat.
- Mulai dengan memeriksa perangkat ADB. Pemeriksaan terakhir berhasil menjalankan ADB di luar sandbox, tetapi daftar perangkat kosong. Jika tersedia, pasang APK21 dan verifikasi M6–M9 di iQOO secara bertahap. Jika tetap kosong, kerjakan gap M9 yang dapat diverifikasi lokal, termasuk persiapan distribusi Windows, tanpa mengarang hasil perangkat atau menandai milestone selesai. Signing key/keputusan terkunci tidak boleh diasumsikan.
- Artefak terakhir: `android-host/app/build/outputs/apk/debug/app-debug.apk` (0.9.0-m9, versionCode21), `windows-client/build/RelWithDebInfo/lelana-client.exe`. Belum dipasang ke iQOO. Semua kode saat ini untracked dalam Git; jangan menganggap diff kosong berarti tidak ada pekerjaan dan jangan menghapus perubahan pengguna.
- Build Windows melalui MSVC vcvars64 + CMake/Ninja di luar sandbox (di sandbox pernah C1902). CTest terakhir4/4 lulus. Android: set ANDROID_HOME ke `C:\Users\<user>\AppData\Local\Android\Sdk`, lalu PowerShell `gradlew.bat :app:assembleDebug :app:m7Checks :app:m8Checks :app:m9Checks`; Gradle menggunakan cache pengguna sehingga sebelumnya dijalankan di luar sandbox. Uji final setelah perubahan terakhir: assembleDebug + m9Checks lulus, regresi M7/M8 juga sudah lulus sebelumnya.
- Jangan membuka uji input otomatis saat Han memakai laptop. Beri tahu sebelum probe membuka pola warna. Ukuran suhu/FPS/latency belum diukur pada HP untuk build baru; ikuti matriks dan measurements, jangan klaim siap rilis.

## Update terbaru M9 (2026-11-03)
- Han meminta lanjut setelah M8 → **M9 aktif**, implementasi ada, penerimaan Phase1 belum lulus. Semua catatan gate lama di bawah mendahului instruksi ini; verifikasi perangkat M6–M8 tetap terbuka.
- ADR-013. HELLO flag bit1 resume, u32 resume_session_id setelah flags; capability bit3. LinkSession menyimpan display/app5menit saat TLS laptop dipercaya putus, stop audio/clipboard/file/video sender, reset input. Resume mensyaratkan fingerprint laptop/id/deadline; revoke/stop/GOODBYE menutup sesi. WELCOME harus mendahului activateControl supaya stats tidak mendahului handshake.
- Windows: heartbeat5detik; main membuat ulang App saat rc4, retry bounded alamat/fingerprint yang sama dengan jendela recovery. Video window dapat dibuat ulang, desktop HP tetap. RetryOptions menjaga fingerprint asli walau percobaan mendapat sertifikat berbeda. Clipboard default mati lagi, file batal, pilihan audio tetap. CSV append per reconnect. Mode debug/plain dan AllowOnce tidak mendapat lease.
- ThermalPolicy bitrate75/50/25% + min1Mbps, recovery30detik. DisplaySession memberi hint Surface FPS60/30/15; tidak mengklaim FPS benar-benar dibatasi. BatterySection memberi instruksi merek (termasuk iQOO/vivo) dan pengaturan publik. Tidak ada hidden API/dependensi baru M9.
- APK **0.9.0-m9 versionCode21**. Windows/Android build dan CTest4/4/JVM m7-m9 lulus. Matriks `docs/m9-test-matrix.md`, angka dan manual `docs/measurements/m9.md`, read-only `tools/scripts/m9-collect-health.ps1`. Belum ada HP untuk uji asli; installer Windows dan signing belum selesai.
- **M9 belum selesai**: perlu resume10detik nyata, FPS/latency sebelum/sesudah, thermal/baterai,2jam/3merek, serta seluruh verifikasi M6–M8. Jangan lompat Phase2 tanpa instruksi Han.

## Update terbaru M8 (2026-11-03)
- Han meminta "next" setelah implementasi M7 → **M8 Audio aktif**, verifikasi M6/M7 tetap terbuka. Catatan larangan mulai M8 di bawah mendahului instruksi Han ini.
- ADR-012. Windows menyediakan Microsoft Opus Audio Decoder MFT (probe nyata); tanpa dependensi baru. Android capture REMOTE_SUBMIX dalam shell → PFD PCM20ms bertimestamp → encoder Opus MediaCodec dan TLS di app → 47802 ATTACH stream3. Fingerprint/session harus sama dengan control.
- AIDL 21 startAudioCapture(token), 22 stopAudioCapture(token); daemon berhenti capture saat Binder token mati. **versionCode 20, versionName 0.8.0-m8**. AudioStream memantau EOF socket dan sakelar HP; kegagalan audio/port audio tidak menutup desktop.
- Windows `audio/`: OpusDecoder, WasapiOutput, AudioClient. Capability bit2; output shared-mode float48k stereo, buffer60ms; late audio dibuang memakai offset PING/PONG. Menu judul Audio laptop, sakelar HP Kirim suara perangkat. Default aktif saat audio attach.
- Build Android/Windows berhasil; CTest3/3 dan JVM m7Checks/m8Checks lulus. Probe memutar sampel nol saja (tidak merekam audio atau memutar media pribadi). `docs/measurements/m8.md` menyimpan angka lokal dan batas bukti.
- `adb devices -l` kosong: APK belum dipasang, capture nyata/encoder/AV-sync <150ms belum teruji. Manual di STATUS; USB pengujian perlu forward47802 tambahan. **Jangan tutup M8 tanpa hasil Han.** Jangan lompat ke M9 kecuali Han memberi instruksi lanjut.

## Konteks terbaru (2026-11-02)
- **Instruksi terbaru Han: lanjut M7 sesuai urutan rencana** (jawaban klarifikasi, bukan permintaan Phase 2). M7 sekarang aktif; M6 tidak ditandai selesai, verifikasi manualnya tetap terbuka. Catatan M6 di bawah mendahului instruksi ini.
- M7 diimplementasikan (ADR-011): capability WELCOME, clipboard opt-in dua sisi, wrapper shell IClipboard (AIDL 19/20), file ATTACH stream 2 pada 47801 ke MediaStore Download. APK **0.7.0-m7 versionCode 19**, daemon wajib diganti Starter. Client Windows menu judul Clipboard dua arah + WM_DROPFILES, worker terpisah, progres judul, file maksimal 2 GiB, antrean 16, laju sekitar 8 MiB/s.
- Build Android dan Windows berhasil. `gradlew.bat :app:m7Checks` menjalankan regresi JVM tanpa framework baru; CTest 2/2 lulus, loopback 100 MiB = 12,5049 s. Lihat `docs/measurements/m7.md`, `docs/STATUS.md`, dan panduan pengguna. Uji tidak memakai clipboard pribadi.
- ADB terakhir tetap kosong; APK M7 belum dipasang. Perlu uji iQOO untuk hidden clipboard API, MediaStore, kelancaran video + transfer, dan pembatalan. **Jangan tutup M7 atau mulai M8 sebelum hasil Han.** Clipboard polling; tunggu sekitar satu detik sebelum paste. Teks fallback input `lelana-text` disaring dari ekspor.
- Han meminta penyelesaian bertahap: mulai bug nama Xiaomi saat memakai iQOO, tetap M6. Catatan lama di bawah adalah arsip.
- Perbaikan Windows: pilih nama menurut fingerprint TLS dalam `App::PrepareConnection`; simpan alamat melalui `TrustStore::RememberConnection` tanpa menimpa nama. `--pair` memaksa pairing ulang pada HP dikenal untuk memperbaiki nama yang sudah salah. Nama dari pairing Izinkan sekali tetap dipakai pada sesi itu.
- Native regression test: aktifkan `-DLELANA_BUILD_TESTS=ON` saat configure CMake, build, lalu CTest. Build RelWithDebInfo + test lulus; build perlu di luar sandbox (C1902 di sandbox).
- ADB di luar sandbox berjalan, daftar perangkat kosong. Belum ada uji iQOO langsung atau perubahan APK. Langkah manual ada di STATUS bagian Tahap 1; jangan tutup M6 atau pindah M7 sebelum hasil Han.

Tanggal: 2026-09-27. Ditulis di akhir sesi M2 (kode M2 selesai; menunggu verifikasi Han + HP uji ke-2).

## Baca dulu (urutan)
1. `CLAUDE.md` — aturan keras proyek.
2. `docs/STATUS.md` — milestone aktif & checklist.
3. `PLAN.md` — §3.2-A, §5.2, §5.3, M2, M3, M3.5 (baru), §10.
4. ADR: `002` (kode sendiri, C++ client), `003` (fondasi Android host), **`004` (Lelana Starter menggantikan Shizuku)**, **`005` (jalur layar virtual + encoder)**.
5. `docs/measurements/m0.md`, **`m2.md`**, `docs/compat.md`.

## Tentang Han (user)
- Pemilik proyek, perusahaan **Laksa**. Bukan developer Android. Jelaskan dalam **bahasa Indonesia sederhana**, beri langkah konkret (perintah PowerShell satu per blok).
- Windows 11 + PowerShell. WSL ada, tapi `sudo` butuh password.
- Han memegang HP. Claude bisa mengecek HP sendiri lewat `adb` bila HP tersambung.
- **Han tidak mau LELANA bergantung pada produk lain** (alasan ADR-004). Pertimbangkan ini untuk setiap dependensi baru.

## Keputusan terkunci (jangan diubah tanpa Han)
- Semua kode ditulis sendiri (ADR-002). scrcpy di `D:\lelana-ref\` hanya untuk dibaca/eksperimen.
- Windows client C++20 native (Win32 + D3D11 + Media Foundation + Schannel + WASAPI), CMake + MSVC. Dimulai M3. **Visual Studio Build Tools belum terpasang** di laptop: minta Han memasangnya di awal M3.
- Android host: Kotlin + Compose. applicationId `com.laksa.lelana`. Port 47800/47801/47802.
- **Hak shell:** Shizuku sementara → **Lelana Starter (M3.5, setelah M3 = GO)**. Kode khusus Shizuku hanya boleh ada di `PrivilegedConnection` + `ShizukuMonitor`.

## Status saat handoff
- M0, M1 selesai (M1 di Fold5). **M2: kode selesai, divalidasi Claude di Fold5.** Menunggu Verifikasi Manual Han (langkah di STATUS.md) dan HP uji ke-2 (DoD: 2 dari 3 HP).
- Repo: belum ada commit (Han belum minta).
- Terpasang di Fold5: LELANA 0.2.0-m2 (versionCode 4).

## Kode baru di M2
- `aidl/`: `createDisplay(Surface,w,h,dpi,options,clientToken)` = 4 → `CreatedDisplay(displayId, flags, fallbackReason, wakeLockHeld)`; `destroyDisplay` = 5; `launchApp(component, displayId, freeform)` = 6 → output `am`. `DisplayOptions` (SYSTEM_DECORATIONS, ALWAYS_UNLOCKED, OWN_FOCUS).
- `privileged/`: `ShellContext` (paket `com.android.shell`), `DisplayController`, `TaskController` (`am start`), `hidden/DisplayWakeLock`, `HiddenApi.newDisplayManager`. `PrivilegedService.rethrowForBinder` mengubah error jadi tipe yang dibawa Binder.
- `app/video/`: `VideoEncoder` (+ `VideoConfig`, `EncodedSink`), `StreamRecorder` (.h264 + .mp4 + .txt), `DebugCapture` (sesi 30 detik). `app/debug/TestPatternActivity` (exported, log `fps=… state=…` per detik). `ui/CaptureSection`.
- **Rekaman dari adb (debug build):**
  `adb shell am start -S -n com.laksa.lelana/.ui.MainActivity --es m2_record TEST_PATTERN --ei m2_seconds 20`
  Extra lain: `--ez m2_freeform true`, `--ez m2_low_latency false`, `--ez m2_fps_cap false`, `--el m2_repeat_us N`. Target: `TEST_PATTERN`, `SETTINGS`, `CHROME`. Pakai `-S`; tanpa itu intent bisa tidak diproses kalau activity ada di belakang lockscreen.
- File: `/sdcard/Android/data/com.laksa.lelana/files/m2/`. Dari Git Bash pakai `MSYS_NO_PATHCONV=1 adb pull …` (tanpa itu path diubah jadi `C:/Program Files/Git/...`).
- Cek video tanpa FFmpeg: `tools/scripts/video-frames.ps1 -Video x.mp4 -Seconds 1,5` → JPG, lalu buka dengan Read.

## Temuan M2 yang memengaruhi M3+
1. **Surface lintas proses OK** → encoder + network tetap di proses app (PLAN §3.2-A).
2. **Repeat frame hanya ±10 kali**, lalu encoder diam pada layar statis. M3: simpan GOP terakhir (keyframe terakhir + frame sesudahnya) di app, kirim ke client baru; permintaan keyframe saat layar diam dilayani dari cache itu (`requestKeyframe()` saja tidak menghasilkan frame kalau tidak ada input baru).
3. **HP dikunci → app di layar virtual berhenti** (Fold5; One UI mengabaikan OWN_DISPLAY_GROUP → display group 0). App jalan lagi saat layar HP menyala walau masih lockscreen. **Keputusan Han (2026-09-27): opsi (a)** — selama sesi, layar HP tetap menyala redup/hitam di atas lockscreen (HP tetap terkunci, desktop tetap jalan). Dikerjakan di **M3**, karena uji GO "tidak putus 15 menit" gagal kalau layar HP mati di tengah uji. Rancangan di ADR-005. Uji di HP non-Samsung.
4. vsync layar virtual mengikuti panel HP (120 Hz). `KEY_MAX_FPS_TO_ENCODER` membatasi encoder ke 60 fps.
5. Freeform via `am start --windowingMode 5` jalan di Fold5 tanpa mengubah setting global.
6. Timestamp frame (`presentationTimeUs`) berbasis `System.nanoTime()`/1000 dari surface. Di M3 jadikan PTS Lelana Link + sinkronisasi jam.

## Jebakan (lama + baru)
- **Naikkan `versionCode`** setiap kode `privileged/` atau AIDL berubah (sekarang 4), kalau tidak daemon lama tetap jalan.
- Compose BOM dipin 2026.06.01 (AGP 8.13.2, Gradle 9.3.1, Kotlin 2.4.20).
- `Settings.Global` via ContentResolver dari shell → SecurityException di Samsung; pakai `settings` CLI.
- PowerShell 5.1: `Set-Content`/`Out-File` bisa menambah BOM. Tulis file lewat tool Write atau Python.
- **Bash tool:** heredoc ke `python -` bisa hang. Tulis script `.py` ke scratchpad lalu `python file.py < /dev/null`. Jangan pakai `cat > file` tanpa input (hang).
- Fold5 punya 2 display fisik; `screencap`/`uiautomator` tanpa `-d` bisa mengambil layar yang salah. Display dalam: `4630947175568309891`.
- Layar HP Han cepat mati di lockscreen (±5–7 s). Saat menguji dari adb, kirim `input keyevent KEYCODE_WAKEUP` berkala. **Jangan ubah setting stay-awake.**
- Rekaman bisa berisi data pribadi Han (Chrome, akun). Jangan dimasukkan ke repo/dokumen; `*.mp4`/`*.h264`/`logs/` sudah di-.gitignore.

## Perangkat
- Samsung Galaxy Z Fold5 `SM-F946B`, serial `SERIAL_HP`, Android 16 (API 36), One UI 8.5, USB. Shizuku jalan (shell).

## Berikutnya
1. Tunggu hasil verifikasi Han. Uji HP ke-2 bila tersedia. (Soal HP terkunci sudah diputuskan: opsi (a), dikerjakan di M3.)
2. Setelah Han menyetujui → M3 (NetworkServer `--insecure-dev`, `protocol/PROTOCOL.md`, Windows client C++, latency-probe memakai `TestPatternActivity`). Minta Han memasang Visual Studio Build Tools (C++).
3. Setelah M3 = GO → M3.5 Lelana Starter (ADR-004).

## Update M3 (2026-09-27, sesi yang sama)
- M2 ditutup untuk Fold5 (Han setuju lanjut; HP ke-2 menyusul). **M3 aktif.**
- Build Tools 2022 (MSVC 14.44) + CMake + Ninja + Windows SDK 26100 **sudah ada** di laptop. Build: `.\windows-client\build.ps1` → `windows-client\build\RelWithDebInfo\lelana-client.exe`. Dari Bash: batch `vcvars64.bat` + `cmake --build` (lihat build.ps1).
- Menjalankan server di HP dari adb: `adb shell am start -S -n com.laksa.lelana/.ui.MainActivity --ez link_insecure_dev true`.
- Client: `lelana-client.exe --insecure-dev --host <ip> [--probe 100] [--duration 900] [--stats-csv f.csv] [--launch pkg/.Act]`. Lewat USB: `adb forward tcp:47800 tcp:47800` + `tcp:47801`, host `127.0.0.1`. CSV latency ditulis ke folder kerja saat ini (pakai `logs/m3/`).
- Hasil USB: p50 48 / p95 60 / p99 70 ms, 60 fps, umur frame tangkap→decode ±22 ms, klik→digambar di HP ±7 ms.
- **Wi-Fi:** HP `192.168.x.x` di 5 GHz (`BSSID-disamarkan`); laptop sering pindah ke 2.4 GHz (`BSSID-disamarkan`) dan router tidak meneruskan antar-band → tidak bisa ping HP. Uji Wi-Fi pertama: 60 fps selama ±8 s lalu macet (kemungkinan besar perpindahan band itu), p50 68 ms dari 17 sampel. Minta Han mengunci laptop ke 5 GHz sebelum uji GO.
- M3 selesai secara teknis: Wi-Fi p95 62 ms, 15 menit 59,8 fps, mode layar redup jalan. **Han memutuskan GO (2026-09-27)** dan meminta M3.5 Lelana Starter (ADR-004) dikerjakan di sesi chat baru.
- Jebakan: `( … ) & cd x && cmd` di Bash → `cd` ikut ke subshell background; taruh `cd` terpisah. PipelineWatcher/CCodec membanjiri logcat; filter per tag.

## Update M3.5 (2026-09-27)
- **Shizuku sudah tidak ada.** Hak shell datang dari Lelana Starter (ADR-006). Kode: `app/.../adb/` (Spake2, AdbKey, AdbTls, PairingClient, AdbConnection, AdbDiscovery), `app/.../starter/` (LelanaStarter, PairReceiver, BootReceiver), `app/.../privileged/` (PrivilegedConnection, BinderProvider), `privileged/.../PrivilegedMain.kt` + `hidden/BinderDelivery.kt`. Kelas `PrivilegedService(context, version)`; AIDL punya `getVersion()` = 7.
- versionCode sekarang 11 (= versi daemon). **Naikkan tiap kode `privileged/` atau AIDL berubah**; app otomatis mengganti daemon lama.
- Pairing: dialog "Pasangkan dengan kode" tertutup bila user pindah app, jadi kode diketik di notifikasi (tombol "Mulai pairing"). Debug: `adb shell am broadcast -n com.laksa.lelana/.starter.PairReceiver --es code 123456` (hanya build debug). Pairing berhasil di percobaan pertama; koneksi TLS tepat sesudah pairing sempat `CERTIFICATE_UNKNOWN`, percobaan ulang (backoff) berhasil.
- Rebind: app tidak bisa terhubung ke soket abstrak proses shell (SELinux). Daemon memantau pid app tiap 1 detik dan mengirim Binder lagi.
- Cek daemon dari adb: `adb shell "ps -A | grep lelana_priv"`; log tag `LelanaStarter`, `LelanaPrivConn`, `LelanaPrivMain`, `LelanaBinderProvider`. Mematikan daemon: `adb shell pkill -f lelana_privileged`.
- Jebakan: Bash tool: `python - <<EOF` hang lagi; tulis skrip `.py` lalu jalankan dengan `< /dev/null`. Build dari Bash lewat `cmd.exe /c gradlew.bat` gagal; pakai PowerShell (`.\gradlew.bat assembleDebug`). `adb shell ls /sdcard/...` dari Git Bash butuh `MSYS_NO_PATHCONV=1`.
- Mengubah pengaturan HP (adb_wifi_enabled) dari adb sudah disetujui Han untuk uji ini. Jangan mengubah pengaturan lain.
- Belum diuji: reboot sungguhan (langkah ada di STATUS.md), HP non-Samsung, Android < 16.

- Bug diperbaiki di akhir M3.5: (1) kartu Starter selalu menampilkan petunjuk pairing walau sudah dipasangkan → kini disembunyikan; (2) setelah reboot daemon baru hidup saat app dibuka → `BootReceiver` kini menyalakan `HostService` (FGS), daemon hidup ±4 s setelah boot tanpa membuka app. Konsekuensi: notifikasi LELANA muncul setelah boot.
- Setelah HP restart, laptop perlu diizinkan lagi untuk USB debugging kalau Han belum mencentang "Selalu izinkan".

## Mulai sesi berikutnya di sini
- **M3.5 selesai (Han, 2026-09-27). Milestone aktif: M4 — Input Lengkap** (PLAN §6). Belum ada kode M4.
- Titik awal: input sekarang hanya klik probe M3 (`link/LinkSession` + client `--probe`). Injeksi input butuh hak shell → method baru di `IPrivilegedService` (kode baru, naikkan versionCode). Keputusan UHID vs inject key event wajib ADR.
- Repo: belum ada commit git (Han belum minta).

## Update M4 (2026-09-27)
- **Kode M4 selesai & diuji Claude di Fold5.** ADR-007 (inject event, bukan UHID). Menunggu keputusan Han soal clipboard saat HP terkunci + Verifikasi Manual (STATUS.md).
- Android: `privileged/hidden/InputInjector` (IInputManager.injectInputEvent + setDisplayId + setActionButton), `privileged/hidden/ImePolicy` (dipanggil di `DisplayController.create`, log `ime=`). AIDL `injectMotion`=8, `injectKey`=9 (oneway). App: `link/LinkInput` (MOUSE/KEY/TEXT → event, satu thread), `debug/InputTestActivity` (target uji, log `LelanaInputTest` dengan `lag_ms`). versionCode 12, 0.4.0-m4.
- Client: `src/input/InputForwarder` (pesan Win32 → Lelana Link, grab via `WH_KEYBOARD_LL`, host key Ctrl kanan), `src/input/KeyMap` (VK → KEYCODE). F1/F11 lokal hanya saat grab off; saat grab on pakai Ctrl kanan + I / F.
- Protokol: `MOUSE` 0x0050, `KEY` 0x0051, `TEXT` 0x0052 (PROTOCOL.md bagian Input).
- **Temuan utama:** HP terkunci → `ClipboardService` tidak memberi clipboard ke app mana pun → Ctrl+C/V & teks non-ASCII gagal. `KeyEvent.ACTION_MULTIPLE` ditolak inject. Belum dibuktikan sebaliknya (HP terbuka) karena butuh PIN Han.
- Alat uji: `tools/scripts/m4-restart.ps1 [-Install] [-Launch comp]` (server + client lewat USB), `tools/scripts/m4-drive.ps1` (dot-source; `Focus-Client`, `Click-Video x y [Right]`, `Drag-Video`, `Scroll-Video`, `Type-Text`, `Send-Chord 0xA2,0x41`, `Save-Client D:\abs\path.png`). Koordinat = piksel video 1920×1080.
- Jebakan:
  - `m4-drive.ps1` mengirim input Windows sungguhan. Ia menolak jalan bila jendela LELANA tidak di depan (sekali sebelum penjagaan ini, ketikan uji masuk ke jendela lain). `Save-Client` butuh path absolut.
  - SendInput `VK_RCONTROL` harus pakai flag extended, kalau tidak terbaca Ctrl kiri (sudah di skrip).
  - `screencap -d <id layar virtual>` tidak bisa; ambil gambar dari jendela client (`Save-Client`).
  - Tangkapan layar bisa berisi data pribadi Han (Chrome, Pengaturan). Simpan di `logs/` (di-.gitignore) saja; pakai `InputTestActivity` untuk uji otomatis.
  - Watchdog client mencatat "waiting for network" saat layar statis (tidak ada frame baru). Normal.
- **Keputusan Han (2026-09-27): HP tidak terkunci selama sesi, hanya redup.** `SessionScreenActivity` memanggil `requestDismissKeyguard` saat jendelanya dapat fokus (kalau dipanggil di `onCreate`, langsung dibatalkan sistem). Diuji: `Bouncer` muncul. Setelah PIN: belum diuji (butuh Han).
- Han juga menanyakan tampilan "seperti mirroring, bukan seperti Samsung DeX". Itu pekerjaan M5 (launcher, taskbar, jendela freeform). Jangan dikerjakan sebelum M4 ditutup Han.

## Update M5 (2026-09-27)
- **M4 selesai (Han). M5 aktif**, kode inti jadi, menunggu verifikasi Han. ADR-008.
- Android: `desktop/DesktopActivity` (wallpaper, exported, dijalankan `am start` oleh shell), `desktop/DesktopShell` (overlay taskbar + Start menu, polling `listTasks`, `WindowPlacer` cascade), `desktop/AppCatalog`. `privileged/hidden/TaskApi` + `TaskController` (list/focus/minimize/close/resize). AIDL 10–15 (`allowOverlay`=15). versionCode 14, 0.5.0-m5. `LinkSession` membuka desktop dulu, lalu `launch` sebagai jendela freeform (pola uji tetap fullscreen). `LinkInput`: Win ditekan sendiri → Start menu.
- Client: `--launch` kini opsional (tanpa itu = desktop); `--probe` otomatis memakai pola uji.
- Debug: `adb shell am broadcast -n com.laksa.lelana/.debug.TaskDebugReceiver --es op list --ei display N` (op: list/focus/minimize/close/resize, `--ei task`, `--es bounds l,t,r,b`), log `LelanaTaskDebug`.
- Jebakan: AIDL baru tanpa menaikkan versionCode → daemon lama menjawab transaksi tak dikenal **tanpa error** (allowOverlay diam-diam tidak jalan). Selalu naikkan. Butuh `ACCESS_NETWORK_STATE` untuk status Wi-Fi taskbar (tanpa itu app crash).
- Jangan jalankan `m4-drive.ps1` saat Han memakai laptop: skrip mengirim input sungguhan.
- Termux belum terpasang di HP (DoD M5).
- Temuan 2026-09-28: task Pengaturan (`com.android.settings.root`) bisa tertinggal di display virtual lama (`dumpsys activity activities` masih menampilkan Display #37/#38 setelah sesi selesai) dan kadang tidak muncul di `getTasks` display aktif. Perlu diselidiki (kebocoran display?) — belum ditangani.
- Menu = overlay; taskbar = view di DesktopActivity (slot bawah) yang dipasang lewat `DesktopShell.onDesktopSlot`.

## Mulai sesi berikutnya di sini (2026-09-28)
- **M5 selesai (Han). Milestone aktif berikutnya: M6 — Discovery + Pairing + TLS.** Ubah STATUS saat memulai.
- Build terpasang di Fold5: versionCode 17 (0.5.0-m5). Client: `windows-client\build\RelWithDebInfo\lelana-client.exe`. Menjalankan: `.\tools\scripts\m4-restart.ps1 [-Install] [-Launch comp] [-Fullscreen] [-Fps N]`.
- Ringkasan M5 (detail ADR-008, `docs/measurements/m5.md`):
  - Desktop = `DesktopActivity` (wallpaper + **taskbar di slot bawah**, bukan overlay, karena Pengaturan/app bank menyembunyikan overlay). Menu (Start, panel jam, klik kanan, pill layar penuh) = overlay; `overlayBlockers` meminimize app penyembunyi saat menu terbuka.
  - Jendela: freeform One UI; snap/susun/mode geser (strip 3 kolom, animasi, touchpad) di `DesktopShell`; jarak 4 px dari tepi (kalau menempel, One UI memindahkan app ke split screen di HP); `keepTaskbarFree` mengubah app fullscreen jadi jendela maksimal, kecuali yang dipilih "layar penuh tanpa header" (Win+F).
  - Input: Win = Start, Win+←/→/↑/↓ snap, Win+Ctrl+←/→ geser strip, Shift+roda/usap samping = geser strip, Win+F layar penuh app.
  - Client: mode jendela default; □ / Ctrl kanan+F = layar penuh; bar di tepi atas saat layar penuh (Mode jendela/Minimize/Tutup); statistik mati (F1 / Ctrl kanan+I). fps otomatis = refresh monitor (HELLO/WELCOME `u16 fps`).
  - AIDL sampai 18 (`setTaskWindowing`). Debug: `TaskDebugReceiver` op list/focus/minimize/close/resize/tile/scroll/scrollby/fullscreen/windowing/bench.
- Permintaan Han yang ditunda: notifikasi app di desktop (Phase 2, tanyakan apakah dimajukan); smart TV/layar tambahan dengan keyboard & mouse fisik ke HP (Phase 3–4, ADR-007); suara (M8).
- Kekurangan yang diketahui: strip belum semulus Fold (dipindah per task dari luar sistem); settle strip ke kolom terdekat sempat kembali ke kolom 0 sekali (belum diselidiki); saat masuk layar penuh app, isi Kalkulator sempat hitam; `Log.d` debug strip masih ada di `DesktopShell`.
- Baterai Fold5 sempat 12–20% saat uji; minta Han mengecas saat uji panjang.

## Update M6 (2026-09-28)
- **M6 aktif, kode selesai, menunggu Verifikasi Manual Han** (STATUS.md). ADR-009, PROTOCOL.md v1, `docs/measurements/m6.md`. versionCode 18 (0.6.0-m6).
- Android: `link/security/` (`LinkIdentity` Keystore EC P-256, `LinkTls` SSLServerSocket TLS 1.3 + needClientAuth + KeyManager Keystore, `TrustStore` SharedPreferences, `PairingCode`), `link/PairingManager` (+ `PairingActionReceiver`), `link/LinkDiscovery` (NSD), `ui/PairingActivity`, `ui/LinkSection` (+ `TrustedLaptopsSection`). `LinkServer` kini selalu jalan bersama `HostService` (TLS); `--insecure-dev` (debug) mengganti server TLS sampai app di-restart. `MainActivity` menyalakan HostService saat dibuka.
- Client: `net/TlsStream` (Schannel, juga mode plain), `net/Discovery` (DnsServiceBrowse/Resolve), `security/` (Crypto BCrypt, ClientIdentity CNG `LELANA Link client` + `%LOCALAPPDATA%\LELANA\client.cer`, TrustStore DPAPI `trusted.dat`). `App::PrepareConnection` memilih HP & mengatur pin. CLI: tanpa argumen = cari HP; `--host`, `--pair`, `--list`, `--forget <fp>`; dev: `--insecure-dev`, `--test-confirm-code` (jawab "Ya" otomatis, HP tetap memutuskan).
- Alat uji: skrip Python di scratchpad sesi (tidak di repo): klien TLS/pairing pakai `ssl` + sertifikat openssl. Tap tombol di HP: `uiautomator dump` + `input tap` (HP harus tidak terkunci; PairingActivity tidak tampil di atas lockscreen, sengaja).
- Jebakan:
  - Tutup `SSLSocket` / kirim lewat TLS **jangan di main thread** (Conscrypt menulis close_notify → NetworkOnMainThreadException). `LinkServer.stop()` & cabut menutup socket di thread sendiri; keputusan pairing dari UI diteruskan dengan `thenAcceptAsync`.
  - Keystore EC key perlu `DIGEST_NONE` untuk dipakai Conscrypt.
  - Laptop Han sempat di SSID "WiFi-Lain" (HP di "WiFi-Uji"): unicast jalan, mDNS kadang tidak. Discovery sempat kosong di percobaan pertama, lalu jalan.
  - Setelah `adb install`, Lelana Starter sempat gagal ke port Wireless debugging lama (ECONNREFUSED, `service.adb.tls.port` kosong); `settings put global adb_wifi_enabled 0` lalu `1` memulihkan.
  - `GetComputerNameA` di laptop Han = "UNNAMED" (nama laptop di daftar HP). Mungkin ganti ke nama yang lebih jelas nanti (Phase 2).
  - Uji probe membuka jendela LELANA (pola uji bar warna) di laptop: Han melihatnya sebagai "garis warna glitch". Beri tahu Han sebelum menjalankan uji yang membuka jendela.
- Di HP ada entri tepercaya "pytest" (skrip uji) — Han diminta mencabutnya (langkah Verifikasi 2).
- Belum: resume sesi setelah putus (M9), UI daftar HP di laptop (Phase 2), uji HP non-Samsung.

