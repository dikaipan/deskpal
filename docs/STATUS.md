# STATUS

## Mode USB dan pilihan Desktop/Mirror di Windows (2026-12-26, 0.11.0)

- [x] Tab Wi-Fi / Kabel USB, kartu Desktop / Mirror, kepala jendela baru (ADR-027). `rust\build.ps1 -Fix`, `assembleDebug`, `assembleRelease`, m7/m8/m9/r6Checks lulus.
- [x] Di I2405, Wi-Fi HP mati: Mirror lewat USB tersambung (menunggu persetujuan tampil layar di HP); Desktop lewat USB diaktifkan dari laptop dan tampil (19–25 fps saat diam hampir penuh, RTT 1,5 ms).
- [x] Diperbaiki: percobaan ulang aktivasi di HP menimpa status aktif.
- [ ] Han: pasang APK terbaru, coba pemakaian biasa (termasuk cabut dan colok lagi kabel).

## Ganti nama ke Deskpal (2026-12-26): lulus build, belum dipasang

- [x] Nama terlihat dan internal diganti (ADR-026). `rust\build.ps1 -Fix`, `assembleDebug`, m7/m8/m9/r6Checks, dan CTest 4/4 lulus.
- [ ] Pasang di HP dan laptop (hapus aplikasi AirDesk lama dulu), pairing sekali.
- [ ] Relay yang sudah terpasang: pasang ulang dan buat kode/undangan baru.
- Paket di `dist\` dan `rust\out\` masih bernama lama; belum dibuat ulang.

## Aktivasi desktop di Pengaturan (2026-12-26): terpasang, belum dicoba

- [x] Pengaturan > Mode Desktop > Aktivasi desktop: tombol "Pasangkan dengan kode" (kode diketik di notifikasi) dan "Aktifkan lagi". Sebelumnya hanya ada di panduan awal dan Bantuan.
- [x] assembleDebug, m7/m8/m9/r6Checks lulus; APK terpasang di I2405.
- [ ] Han: buka barisnya, pasangkan lewat notifikasi, cek status jadi "Aktif".

## Pilihan bahasa jadi ikon di bar atas HP (2026-12-26): terpasang, belum dicek di layar

- [x] Ikon bahasa di kanan bar atas (menu Indonesia / English, Android 13+); bagian "Bahasa / Language" di Pengaturan HP dihapus.
- [x] assembleDebug, m7/m8/m9/r6Checks lulus; APK terpasang di I2405.
- [ ] Han: buka kunci HP, ketuk ikon, ganti bahasa bolak-balik.

## Tampilan baru, dua bahasa, panduan, kredit (2026-12-26): terpasang, sebagian belum dicek

Diminta Han; ADR-024.

- [x] Pengaturan HP dikelompokkan, ikon garis buatan sendiri (`ui/Icons.kt`) tanpa kotak; judul bagian tanpa huruf kapital semua.
- [x] Panduan Wi-Fi, TV, dan jaringan lain di HP; tombol Panduan di laptop; TV selalu terlihat di Beranda dan Pengaturan.
- [x] Pilihan bahasa di HP dan laptop. Beranda HP Inggris dan jendela pemilih laptop Inggris dicek lewat gambar layar.
- [x] "Developed by Handika Juliansyah" + logo GitHub (Octicons, MIT) ke github.com/dikaipan.
- [x] Ajakan dukungan setelah 3 sambungan; "Nanti" menunda 3 sambungan lagi. Pop-up laptop dicek lewat gambar.
- [x] assembleDebug, m7/m8/m9/r6Checks, dan `rust/build.ps1` lulus.

Cek manual (Han):
- [x] HP: pop-up sudah dijawab di HP ini (hitungan buatan untuk cek), jadi tidak muncul lagi di HP ini. Untuk melihatnya ulang, hapus data "rate" atau pasang ulang.
- [ ] HP: Pengaturan, buka baris Laptop, TV, jaringan lain; ganti Bahasa bolak-balik; ketuk kredit.
- [ ] Laptop: Pengaturan, "Bahasa / Language"; Panduan; kredit membuka peramban.
- [ ] Sambungkan laptop: menu dan taskbar desktop sesuai bahasa; setelah 3 sesi, pop-up muncul di kedua sisi.
- [ ] Repo publik belum ada: tombol dukungan masih ke profil. Ganti `GITHUB_URL` (HP) dan `URL` (`credit.rs`) bila repo dibuat.
## TV T1 — desktop di layar TV (2026-12-26): jalan di layar tiruan, belum diuji di TV

Diminta Han; rencana `docs/TV-PLAN.md`, ADR-023.

- [x] "Tampilkan di TV" di Beranda (muncul bila ada layar tambahan), `tv/TvActivity.kt`, `tv/TvDesktop.kt`; laptop mendapat `busy` selama TV dipakai.
- [x] `assembleDebug`, m7/m8/m9/r6Checks lulus.
- [x] Dipasang di I2405 (14.31). Dengan layar tiruan, log: layar virtual desktop 1920x1080 dibuat, DesktopActivity dan DesktopShell berjalan.
- [x] Saat layar HP tidur, desktop dipindah ke permukaan cadangan (`TV gone; desktop kept`).
- [x] Layar tiruan menampilkan wallpaper dan taskbar. Keluar ke Beranda HP lalu kembali: aplikasi Pengaturan tetap terbuka di tempatnya.
- [x] Layar TV hitam (`airdesk-desktop powerMode=Off`) terjadi bila desktop **dibuat** saat HP terkunci. Kini desktop baru dibuat setelah kunci dibuka. Diuji dengan kunci sungguhan (14.42): muncul sendiri.
- [x] Sesi TV yang sudah berjalan lalu HP dikunci dan dibuka: desktop pulih (catatan awal bahwa ini gagal keliru).
- [ ] Belum diuji: "Tampilkan di TV" dari Beranda, tiga aplikasi sekaligus, menu Start, laptop mendapat `busy`.
- [ ] Belum diuji dengan TV sungguhan (Miracast).

Uji tiruan: `adb shell am start -n com.laksa.airdesk/.tv.TvActivity --ez simulate true`.

## Putar seluruh desktop dan barisan semua aplikasi (2026-12-26): terpasang, belum dicoba

Menggantikan "tombol Putar" di bawah, yang hanya memutar satu jendela.

- [x] Tombol Putar / Win+R mengubah ukuran layar virtual (melebar ↔ tegak seukuran layar HP); aplikasi tetap terbuka. Encoder dibuat ulang; client Windows mengikuti ukuran video. AIDL `resizeDisplay`, `versionCode` 34.
- [x] Semua aplikasi terbuka tampil berjajar (3 kolom; tegak: 1). Yang tidak muat digeser (seret tepi atas jendela, Shift+roda, panah di taskbar).
- [x] `rust\build.ps1`, `assembleDebug`, m7/m8/m9/r6Checks lulus; APK terpasang.
- [x] Diuji di I2405 (3456x1944, Wi-Fi): tiga-empat aplikasi berjajar, seret tepi atas menggeser barisan, Putar ke tegak dan kembali. Taskbar tegak dirapikan (ikon di kiri, tray hanya jam).
- [x] Aplikasi dari menu Start dibuka langsung di kolomnya (`launchAppAt`, versionCode 35); layar pembuka tidak lagi menimpa aplikasi sebelah (dicek dengan Catatan).
- [ ] Belum diuji: Shift+roda, panah taskbar, aplikasi POS, resume saat tegak.
- Proses privileged versi 35 dijalankan lewat adb USB karena Debugging nirkabel mati; hilang bila HP direboot.

## Tombol Putar dan geser jendela (2026-12-26): terpasang, belum dicoba

- [x] Rel laptop punya tombol ke-4 **Putar**; sama dengan Win+R. Dikirim sebagai pesan KEY, protokol tidak berubah.
- [x] Jendela freeform bisa digeser dengan menyeret 40 dp teratasnya (klik di situ tetap klik); Alt+seret tetap ada.
- [x] `rust\build.ps1`, `assembleDebug`, m7/m8/m9/r6Checks lulus. APK terpasang di I2405, client tersambung.
- [ ] Belum dilihat atau dicoba dengan mouse.

## R7 — Relay internet (2026-12-26): sesi layar lewat relay berjalan di I2405 (via USB), belum diverifikasi Han

Diminta Han sebelum R6 diverifikasi. Rancangan: ADR-022, `protocol/RELAY.md`.

- [x] Server `airdesk-relay` (`serve`, `enroll`, `revoke`).
- [x] HP: Pengaturan > Jaringan lain (kode HP + saklar), koneksi keluar ke relay, pairing lewat relay ditolak, bitrate maks 4 Mbps.
- [x] Client Windows: kode laptop di "Ketik alamat HP", baris "HP lewat internet", hanya HP yang sudah dipercaya.
- [x] `rust\build.ps1 -Release` lulus; `assembleDebug`, m7/m8/m9/r6Checks lulus.
- [x] `tools\scripts\r7-e2e.ps1` lulus: relay asli + jembatan HP (Kotlin, di JVM) + jembatan client (Rust), tiga aliran, di loopback. AirDesk Link diganti server gema, jadi sesi layar sungguhan lewat relay **belum** diuji.
- [x] I2405, mode Mirror, relay di laptop, HP menjangkaunya lewat `adb reverse` (USB, bukan Wi-Fi): HP "Reachable from the internet", client release tersambung dengan kode laptop, sesi 864x1920 30 detik, 895 frame (rata-rata 29,3 fps), sekitar 2,0 Mbps rata-rata, RTT 2,7–4,6 ms.
- [ ] Bitrate sesaat melewati batas 4 Mbps: 3 dari 29 sampel, tertinggi 8,7 Mbps. Batas hanya target encoder.
- [ ] Belum diuji lewat relay: sentuh/ketik, suara, kirim berkas, mode Desktop, mematikan saklar, cabut laptop.
- [x] Sesudah uji: relay uji dimatikan, kode relay uji dihapus dari HP.
- [ ] Latensi/bitrate lewat jaringan nyata belum diukur (`docs/measurements/`).
- [ ] VPS, build Linux, uji dari jaringan berbeda, bukti lalu lintas di relay hanya TLS.

Paket PC server (`tools\scripts\r7-paket-server.ps1`, lihat `docs/RELAY-SERVER.md`): bagian tanpa
hak Administrator diuji; pemasangan otomatis belum.

Undangan relay (ADR-025): `rust\build.ps1`, `assembleDebug`, m7/m8/m9/r6Checks lulus.
- [x] I2405 lewat Wi-Fi: undangan uji dikirim sesudah pairing, Han menekan Allow, HP menyimpan server. Sambungan lewat relay sementara di PC (bukan USB): sesi Desktop 3456x1944, 20 detik, 344 frame, RTT 5-6 ms.
- [x] Layar persetujuan muncul sendiri di I2405: dari layar utama, AirDesk tidak di depan, layar muncul sekitar 4 detik setelah laptop tersambung (izin Tampil di atas aplikasi lain aktif, Aksesibilitas mati). Han mengonfirmasi berhasil. Sebab kegagalan sebelumnya tidak diketahui; perubahan kode hanya berpengaruh bila Aksesibilitas aktif atau izin belum diberikan (peringatan di Beranda).
- [x] Ikon info Desktop/Mirror tampil di I2405 dan membuka penjelasan.
- [ ] Pencarian otomatis di client release tidak menemukan HP (dugaan firewall); Ketik alamat HP berhasil.
- [ ] Daftar laptop tepercaya di HP sempat kosong tanpa diketahui sebabnya.
- [ ] Belum dicoba: tombol Buka undangan (pilih berkas), jaringan berbeda.

### Verifikasi Manual untuk Han (R7, tahap jaringan lokal)

1. Di laptop: `.\tools\scripts\r7-relay-lokal.ps1`. Simpan dua kode yang tercetak; izinkan firewall untuk jaringan privat.
2. Pasang APK debug terbaru di HP. Pastikan laptop sudah dipercaya (sambungkan sekali seperti biasa).
3. HP: Pengaturan > Jaringan lain, tempel kode HP. Statusnya harus "Siap dihubungi dari internet".
4. Laptop: buka client release terbaru, Ketik alamat HP, tempel kode laptop, Sambungkan. Coba layar, ketik, suara, kirim berkas.
5. Matikan saklar di HP: sambungan lewat internet harus putus. Cabut laptop di HP: harus ditolak.

Ini baru membuktikan jalur lewat relay di satu jaringan. Uji dari jaringan berbeda menunggu VPS.

## Ukuran dan kerapatan desktop otomatis (2026-12-26)

- [x] Han: teks utuh tetapi terlalu besar di 2560x1440. Target kini 720 dp tinggi: I2405 3456x1944 @ 432 dpi, 60 fps, probe p95 117,4 ms. Belum dinilai Han.

- [x] Kerapatan desktop = kerapatan layar HP; 2560x1440 bila di atas 320 dpi dan encoder sanggup, selain itu 1920x1080 (`video/DesktopProfile.kt`). Aturan khusus I2405 dan Redmi Pad 2 (288 dpi, ADR-010) dihapus.
- [x] Dipasang di I2405: sesi 2560x1440 @ 432 dpi 60 fps, probe p95 118,6 ms (`docs/measurements/desktop-1440p.md`); taskbar tampil, audio aktif.
- [ ] Han memeriksa teks ANOA, POS, dan ukuran jendela.
- [ ] Hanya diuji di I2405. HP lain, termasuk Redmi Pad 2 dan Fold5, belum.


## Teks terpotong di ANOA (2026-12-26): penyebab ditemukan, belum diperbaiki

- [x] Diuji di I2405: desktop 240 dpi memotong teks ANOA (React Native); 432 dpi (sama dengan HP) utuh. Dikembalikan ke 240 dpi.
- [ ] Perbaikan belum dipilih: kerapatan desktop sama dengan HP perlu resolusi virtual lebih besar.
- [x] Lebar jendela aplikasi tegak mengikuti lebar HP (467 dp, sebelumnya 320 dp). Build dan m9/r6Checks lulus; belum dipasang.


## Ukuran jendela otomatis + Putar, dan perbaikan audio (2026-12-26): kode selesai, belum dipasang

- [x] Aplikasi khusus tegak (orientasi portrait di manifest) dibuka selebar HP; aplikasi lain tetap dibuka melebar. DPI tidak diubah.
- [x] Menu klik kanan ikon taskbar: **Putar (tegak / melebar)**.
- [x] Audio: encoder ditunggu sampai +-2 detik sebelum dianggap gagal (`AudioStream.kt`).
- [x] `assembleDebug`, m7/m8/m9/r6Checks lulus.
- [x] Dipasang di I2405 13:2x; audio aktif pada pemeriksaan singkat; satu aplikasi tegak terbuka selebar HP (+-480 px).
- [ ] Di aplikasi ANOA sebagian baris teks terpotong pada ukuran itu; sebab belum diketahui. Putar, POS, dan audio jangka panjang belum diuji.

## Uji Claude di I2405 (2026-12-26): sebagian

- [x] APK debug (24/12 05:44) terpasang; client debug tersambung lewat Wi-Fi ke desktop 1920x1080.
- [x] Log client: satu sesi 864x1920 putus, muncul "Sesi di HP sudah berakhir", lalu tersambung lagi. Pemicunya tidak diketahui.
- [ ] **Bug audio:** judul menjadi "Audio belum tersedia"; log: `Encoder Opus tidak menerima PCM`. Kemungkinan sebab (dari kode, belum dibuktikan): `AudioStream.kt` hanya menunggu buffer input encoder 10 ms lalu menghentikan audio untuk sisa sesi.
- [ ] Belum diuji: input mouse/keyboard, putus Wi-Fi, matikan proses aplikasi (mouse laptop sedang dipakai).
- [x] Tes e2e HP tiruan lulus; `tests.rs` diperbaiki (tes audio tidak menyalakan `audio: true`).

## Alur connect Windows disederhanakan (2026-12-24): kode selesai, belum diverifikasi Han

- [x] Penunjuk 3 langkah: Pilih HP → Hubungkan → Mulai. Panel instruksi kiri dihapus.
- [x] Satu tujuan per layar: daftar HP, ketik alamat, pengaturan (Pasangkan ulang pindah ke sini).
- [x] Layar tunggu "Menghubungkan" dan "Setujui di HP" (`app/progress.rs`); jendela pemulihan memakai tampilan yang sama.
- [x] `rust\build.ps1` (fmt, clippy, tes) lulus.
- [x] Dilihat Claude: daftar HP, pengaturan, alamat, menghubungkan, dialog gagal.
- [ ] Belum dilihat: dialog kode, "Setujui di HP", pemulihan, sambungan sukses, skala 125–150%. Installer `rust\out\0.10.0` dibangun ulang dengan tampilan baru (nomor versi tetap 0.10.0), belum dipasang.

### Verifikasi Manual (Han)

```powershell
D:\Proyek-E\lelana\rust\target\x86_64-pc-windows-msvc\debug\airdesk-client-rs.exe
```

1. Pilih HP → Sambungkan: muncul "Menghubungkan", lalu desktop.
2. Pengaturan → Pasangkan ulang → Selesai → Sambungkan: cocokkan kode, lalu "Setujui di HP".
3. Matikan Wi-Fi laptop 10 detik saat tersambung: layar pemulihan, lalu desktop kembali.

**R4 selesai** (diverifikasi Han 2026-12-23: "R4 oke"). **R5 selesai** (diverifikasi Han 2026-12-23: "R5 oke"). R3 masih menunggu sisa verifikasi input dari Han. Sisi Windows didahulukan atas permintaan Han. R0 dan R1 selesai (ADR-018). Uji M9 minimal Han masih terbuka. Sisa M9 dan verifikasi M6–M8 dipindah ke R4/R5 sesuai `docs/MERGE-PLAN.md`.

### Uji M9 minimal untuk Han (baseline client C++)
1. Resume: sesi TLS ke iQOO, buka beberapa app dan ketik teks, putuskan Wi-Fi laptop 10 detik lalu sambungkan lagi. Desktop harus kembali ke sesi/layout/teks yang sama. Bila Wi-Fi 10060 masih menghalangi, lakukan lewat forward USB dan catat bahwa uji Wi-Fi belum valid.
2. Baseline: jalankan latency probe dan catat FPS (USB, dan Wi-Fi bila bisa) dengan APK dan client C++ terbaru. Angka ini menjadi pembanding DoD R3 di `docs/measurements/m9-baseline.md`.

## Perbaikan resume: client berhenti bila sesi di HP sudah tidak ada (2026-12-24): kode selesai, belum diverifikasi Han

Masalah (temuan R6): sesudah proses AirDesk di HP mulai ulang, client mengulang resume sekitar 290 detik dan terus ditolak `ERROR 3`, kode yang sama dengan "HP belum sadar koneksi putus".

- [x] HP mengirim `ERROR 7` (sesi sudah tidak ada) bila resume tidak akan pernah berhasil: proses mulai ulang, sesi diakhiri, lewat 5 menit, atau trust dicabut. `ERROR 3` tetap untuk kasus yang boleh dicoba lagi (`protocol/PROTOCOL.md` "Resume").
- [x] Client Windows berhenti pada kode 7 dan menampilkan dialog **Sesi di HP sudah berakhir**; **Coba lagi** memulai desktop baru.
- [x] `rust\build.ps1` (fmt, clippy, tes termasuk tes loopback baru), `assembleDebug`, dan m7/m8/m9/r6Checks lulus. Tes e2e bertanda `--ignored` tidak dijalankan.
- [ ] Belum diuji di HP. APK dan client harus sama-sama versi baru; installer `rust\out\0.10.0` belum dibangun ulang.

### Verifikasi Manual resume (Han)

Pasang APK, lalu jalankan client hasil build ini:

```powershell
adb -d install -r D:\Proyek-E\lelana\android-host\app\build\outputs\apk\debug\app-debug.apk
```

```powershell
D:\Proyek-E\lelana\rust\target\x86_64-pc-windows-msvc\debug\airdesk-client-rs.exe
```

1. Sambungkan laptop ke HP, lalu matikan proses aplikasi:

```powershell
adb -d shell am force-stop com.laksa.airdesk
```

2. Laptop menampilkan jendela "memulihkan". Buka lagi AirDesk di HP. Dalam beberapa detik harus muncul dialog **Sesi di HP sudah berakhir**, bukan menunggu 5 menit. **Coba lagi** harus membuka desktop baru.
3. Sambungkan lagi, matikan Wi-Fi laptop 10 detik, lalu nyalakan. Desktop harus kembali ke sesi yang sama tanpa dialog.

## UI dan alur pemakaian (HP + Windows, 2026-12-24): kode selesai, belum diverifikasi Han

Rancangan yang disetujui Han: `docs/design/rancangan-ui.html`.

- [x] Sistem desain yang sama di HP dan Windows: warna, huruf, kartu, tombol kapsul (`ui/AirDeskTheme.kt`, `ui/Components.kt`, `app/theme.rs`).
- [x] HP: panduan 4 langkah saat pertama dipakai, Beranda dengan satu status dan satu tombol, Bantuan menurut masalah, layar kode pairing baru, teks gagal tanpa istilah teknis. Mode Mirror / Bantuan (R6) tetap ada.
- [x] Alat debug hanya di build debug: Pengaturan → ketuk tulisan versi 7 kali.
- [x] Windows: tombol Sambungkan, panel cara menyambungkan, alamat dan pengaturan tersembunyi sampai diminta, dialog kode besar, dialog gagal dengan langkah perbaikan dan Coba lagi, teks pemasang diperjelas.
- [x] `assembleDebug`, m7/m8/m9/r6Checks lulus; fmt, clippy, dan tes Rust lulus. `lintDebug` hanya gagal pada 3 error lama. `testDebugUnitTest` gagal karena tidak ada tes JUnit (cek memakai tugas `*Checks`). Tanpa dependensi baru.
- [x] Dilihat Claude di Windows: pemilih HP, alamat + pengaturan, dialog gagal, dialog kode.
- [x] Perbaikan dari temuan R6: Beranda tidak lagi menulis "Tersambung" saat mirror menunggu persetujuan atau berhenti.
- [ ] **Belum dilihat Claude:** semua layar HP. Sesi R6 memasang APK sekitar 04:53 (UI baru); Claude memasang APK terbaru termasuk perbaikan di atas pada 05:03, atas persetujuan Han.

### Perbaikan navbar (masukan Han, 2026-12-24)

- [x] HP: menu bawah memakai komponen Android asli (sorotan kapsul, bukan kotak).
- [x] Jendela laptop: rel Kembali / Beranda / Aplikasi berbentuk kapsul, ikon gaya Android, nama tombol, sorotan bulat, mengikuti skala layar. Bentuk dilihat Claude di 100%; sorotan belum dicoba dengan mouse.
- [x] Taskbar desktop: sorotan bulat, tombol dikelompokkan dalam kapsul, pemisah antara tombol dan aplikasi, status di kapsul. **Belum dilihat** (perlu sesi ke HP).
- Cek: pasang APK, sambungkan, arahkan mouse ke tombol taskbar dan rel, coba juga skala Windows 125–150% dan layar penuh.

### Sistem desain dan Beranda baru (permintaan Han, 2026-12-24)

- [x] Aturan warna, huruf, jarak, sudut: `docs/design/design-system.md`, diterapkan ke HP, desktop Android, dan jendela Windows.
- [x] Beranda: sakelar Suara ke laptop dan Salin-tempel, kartu laptop terakhir, ilustrasi HP ke laptop.
- [ ] Belum dipasang ke HP dan belum dilihat di layar.
- Cek: Beranda, Pengaturan, Bantuan, layar kode pairing; di laptop: pemilih, dialog, bilah judul, rel, desktop (menu Start, panel jam, menu jendela, layar penuh).

### Putaran masukan ketiga (2026-12-24)

- [x] Kepala halaman HP memakai logo aplikasi yang asli; menu bawah tanpa latar putih.
- [x] Ilustrasi HP ke laptop beranimasi (mati bila animasi sistem dimatikan).
- [x] Mode dinamai "Desktop" dan "Mirror" (pilihan Han) dengan satu baris penjelasan.
- [x] Bantuan diringkas: tiga cek cepat dan daftar masalah yang bisa dibuka.
- [ ] Belum dipasang dan belum dilihat di layar.
- [x] Pilihan Desktop / Remote HP tidak lagi terkunci: saat tersambung, muncul konfirmasi untuk mengakhiri sesi lalu ganti.
- [x] Ilustrasi kartu diluruskan (lencana di tengah, jarak sama); ikon "Setelah HP restart" yang rusak diganti.

### Navbar bersih (2026-12-24)

- [x] Menu bawah HP: tanpa latar dan tanpa kapsul; hanya ikon terpilih yang berwarna.
- [x] Rel di jendela laptop: hanya ikon, tanpa latar dan tanpa nama; sorotan bulat tipis saat diarahkan. Tampilan diam dan sorotan dilihat Claude; klik belum dicoba dengan mouse.
- [x] Taskbar desktop: kapsul dan garis pemisah dihapus.
- Cek: klik ketiga ikon rel saat tersambung, juga di layar penuh dan wallpaper terang.

### Verifikasi Manual UI (Han)

Pasang APK (HP tersambung lewat adb):

```powershell
adb -d install -r D:\Proyek-E\lelana\android-host\app\build\outputs\apk\debug\app-debug.apk
```

Buka pemasang Windows (belum ditandatangani: bila SmartScreen muncul, pilih Info selengkapnya → Tetap jalankan):

```powershell
D:\Proyek-E\lelana\rust\out\0.10.0\airdesk-setup-0.10.0-x64.exe
```

1. HP: buka AirDesk. Bila sudah siap, Beranda menulis **Siap disambungkan**. Untuk melihat panduan: Bantuan → Ulangi panduan dari awal.
2. HP: ikuti panduan dari kondisi belum aktif (Pengaturan → Apps → AirDesk → hapus data). Catat langkah yang membingungkan. Perlu memasangkan ulang laptop sesudahnya.
3. HP: matikan Wi-Fi, matikan koneksi, cabut izin tampil di atas aplikasi lain. Setiap kali Beranda harus menyebut masalahnya dan tombolnya membawa ke perbaikan.
4. Laptop: buka AirDesk dari Start Menu, tanpa jendela terminal. Pilih HP → Sambungkan.
5. Laptop: Pengaturan → Pasangkan ulang → Sambungkan. Cocokkan kode di dialog baru dan di HP.
6. Laptop: matikan Wi-Fi HP lalu Sambungkan. Muncul **HP tidak menjawab** dengan tombol Coba lagi dan Kembali.
7. Periksa tampilan pada ukuran huruf HP besar dan skala layar Windows 125–150%.

## R6 — Mode Mirror / Bantuan (Android, 2026-12-24): diuji Claude di I2405, menunggu Verifikasi Manual Han

- [x] Pilihan mode di HP: Desktop atau Mirror / Bantuan (ADR-021). Client Windows dan protokol tidak diubah.
- [x] Dengan Starter: cermin display 0 + sentuhan lewat proses `privileged` (Android 14+).
- [x] Tanpa Starter: MediaProjection (persetujuan setiap sesi) + layanan Aksesibilitas; notifikasi/tombol "Lanjutkan" bila capture berhenti.
- [x] `assembleDebug`, m7/m8/m9Checks dan r6Checks lulus. versionCode 33.
- [x] `lintDebug`: tidak ada error di berkas R6. Lint tetap gagal karena error lama (`DesktopActivity`, `AdbConnection`, `PairingClient`, `RemoteSubmix`, `BinderDelivery`, `AudioCaptureProbe`).
- [x] Diuji Claude di I2405 (Android 17), jalur **Starter**, lewat Wi-Fi (2026-12-24, izin Han): video 864×1920 tampil, klik = ketuk, seret dan roda menggulir, ketik + Backspace, klik kanan = Kembali, tombol Beranda, klik tepat saat HP mendatar.
- [x] Sesudah uji: pilihan mode dikunci selama sesi berjalan (sebelumnya bisa diganti dan layar HP menulis "Workspace terhubung").
- [x] Jalur **tanpa Starter** di I2405 (2026-12-24): persetujuan berbagi layar muncul dan layar tampil; ketuk, seret, roda, klik kanan = Kembali, Beranda bekerja. Kontrol Mirror dinyalakan lewat Aksesibilitas (Claude, atas permintaan Han); tidak ada penghalang "setelan terbatas".
- [x] Bug ketik tanpa Starter diperbaiki (tiap huruf menimpa isi kolom karena salinan kolom usang) dan diuji ulang: `halo` + Backspace benar.
- [x] Kunci HP pada sesi tanpa Starter → laptop "Menunggu persetujuan di HP", HP menampilkan **Lanjutkan**; sesudah disetujui gambar kembali di sesi yang sama.
- [x] Sesudah R6, mode Desktop tetap tersambung dan menampilkan desktop (cek singkat).
- [ ] **Belum diuji:** kunci HP saat sesi Starter, latensi, "Hentikan" dari notifikasi.
- Temuan: memasang ulang APK mematikan layanan Aksesibilitas; perlu dinyalakan lagi.
- Temuan (UI baru): beranda HP menulis "Tersambung" walau berbagi layar masih menunggu persetujuan atau berhenti.
- Temuan: bila proses aplikasi HP mulai ulang, client terus mencoba resume dan ditolak "ERROR 3" (perlu ditutup lalu dibuka lagi).
- Temuan: judul client berubah menjadi "Audio belum tersedia" di tengah sesi (sebabnya belum diselidiki); satu putus control ("Read timed out", 04:41) pulih sendiri 22 detik kemudian, sebabnya belum diketahui.
- Proses Starter versi 33 dijalankan manual lewat adb, karena aplikasi di HP ini belum dipasangkan dengan Starter.

### Verifikasi Manual R6 (Han)

Pasang APK (HP tersambung lewat adb):

```powershell
adb install -r D:\Proyek-E\lelana\android-host\app\build\outputs\apk\debug\app-debug.apk
```

**A. Dengan Starter**
1. Buka AirDesk di HP, pilih **Mirror / Bantuan**, nyalakan "Tanpa dialog persetujuan" (jalur Starter). Sambungkan dari laptop.
2. Laptop harus menampilkan layar HP (tanpa dialog di HP). Klik = ketuk, seret = geser, tahan = tekan lama, roda = gulir.
3. Klik kanan / Esc = Kembali; tombol Windows = Beranda; Win+Tab = aplikasi terbaru. Ketik teks di kolom isian.
4. Putar HP ke mendatar: gambar diberi bilah hitam dan klik tetap tepat sasaran.
5. Kunci HP lalu buka lagi dari laptop/HP: gambar kembali tanpa memutus sesi.

**B. Tanpa Starter**
1. Matikan "Tanpa dialog persetujuan". Tekan "Aktifkan kendali" dan nyalakan Kontrol Mirror (bila ditolak: Info aplikasi AirDesk → ⋮ → Izinkan setelan terbatas).
2. Sambungkan. HP harus meminta persetujuan (dialog atau notifikasi); laptop menampilkan "Menunggu persetujuan di HP". Pilih seluruh layar.
3. Ulangi langkah A2–A4. Seret baru berjalan saat tombol mouse dilepas.
4. Kunci HP. Buka kunci: ada notifikasi **Lanjutkan**. Ketuk, setujui lagi; gambar dan kontrol kembali di sesi yang sama.
5. Putuskan laptop, sambungkan lagi: persetujuan harus muncul lagi.
6. Ketuk **Hentikan** di notifikasi berbagi layar: sesi di laptop berakhir (client akan mencoba menyambung ulang; tutup jendelanya).

**C.** Kembali ke **Desktop** dan sambungkan: desktop bekerja seperti sebelumnya.

## Ganti nama ke AirDesk (2026-12-22)

- [x] Nama yang terlihat diganti (ADR-019). Build/tes Rust dan C++ (CTest 4/4) lulus; APK debug terbangun, belum dipasang ke HP.
- [x] Nama internal juga diganti (Han: "ganti semuanya"; ADR-019). Rust build/tes, fixture, CTest 4/4, dan APK `com.laksa.airdesk` lulus setelahnya. Perlu pasang ulang di HP dan pairing sekali.

## R5 — Jendela pemilih HP dan pemasang (Rust, 2026-12-23)

- [x] Dibuka tanpa opsi: jendela pemilih HP (setara ADR-016): HP tersimpan dan yang ditemukan, alamat manual, audio, layar penuh, FPS, pairing ulang. Sesudah desktop ditutup atau gagal, kembali ke jendela ini.
- [x] Build release tanpa jendela terminal. Untuk opsi CLI (`--list` dsb.) pakai build debug.
- [x] Pemasang per pengguna (ADR-020), versi 0.10.0: `.\rust\package.ps1` → `rust\out\0.10.0\airdesk-setup-0.10.0-x64.exe` (unsigned). Tanpa crate baru.
- [x] `rust\build.ps1 -Release` dan pemeriksaan paket lulus (isi paket, hash client, sintaks uninstall, tidak bergantung VCRUNTIME140). Tes baru: daftar HP, alamat manual, pemasangan ulang menimpa berkas.
- [x] Dicoba Claude: jendela tampil, menemukan I2405 (192.168.x.x), pesan "HP belum terjangkau" saat HP tidur/terkunci, alamat tetap terisi.
- [x] Verifikasi Manual di bawah: Han menjawab "R5 oke" (2026-12-23). Hasil per langkah, termasuk laptop kedua, tidak dirinci.

### Verifikasi Manual R5 (Han)
1. Buka kunci HP, pastikan AirDesk aktif.
2. Pasang versi lama dulu: `.\rust\out\upgrade-from\airdesk-setup-0.9.0-m9-x64.exe`. Buka AirDesk dari Start Menu, sambungkan sekali, lalu tutup. (Berkas ini dibangun 2026-12-23 dari sumber C++ sekarang; paket `lelana-setup-0.9.0-m9` lama memakai nama dan data LELANA, jadi tidak dipakai sebagai asal upgrade.)
3. Upgrade: `.\rust\out\0.10.0\airdesk-setup-0.10.0-x64.exe`. Buka dari Start Menu: tidak ada terminal, tidak diminta pairing lagi, ikon AirDesk.
4. Pilih HP → Buka workspace. Tutup jendela desktop: jendela pemilih muncul lagi.
5. Windows Settings → Apps → Installed apps → AirDesk → Uninstall. Aplikasi dan pintasan hilang; `%LOCALAPPDATA%\AirDesk` (pairing) tetap ada.
6. Pasang lagi, lalu ulangi pasang dan sambungkan di laptop kedua.

## Logo (2026-12-23)

- [x] Logo AirDesk (dua siku putih di atas toska `#08766F`, dari proyek lama milik Han) dipakai untuk ikon aplikasi Android dan ikon `airdesk-client-rs.exe` (`rust/crates/client-win/build.rs`, tanpa crate baru). APK baru sudah dipasang di HP I2405. Client C++ tidak diubah.
- [ ] Han memeriksa ikon di daftar aplikasi HP, taskbar, dan File Explorer.

## R4 — Audio, clipboard, file, sambung ulang, pencarian HP (Rust, 2026-12-23)

- [x] Audio: Opus Media Foundation + WASAPI, menu "Audio laptop" (bawaan menyala), status di judul jendela, audio telat dibuang.
- [x] Clipboard teks dua arah: bawaan mati, menu "Clipboard dua arah", maks 60 KB, isi tidak dicatat.
- [x] Kirim file: seret ke jendela; satu soket per file, antrean 16, maks 2 GiB, 8 MiB/s, progres di judul.
- [x] Sambung ulang: sesi dipulihkan sampai 290 detik; menutup jendela tunggu membatalkan.
- [x] Pencarian HP (DNS-SD): `--host` kini opsional; `--list`, `--forget <awalan>`, `--audio-port`.
- [x] Tanpa crate baru (hanya fitur tambahan crate `windows`). Protokol tidak berubah.
- [x] `rust\build.ps1` (debug dan `-Release`) lulus. Tes e2e HP tiruan lulus: sesi diputus lalu pulih, audio mengalir ke WASAPI.
- [x] Diuji Claude di HP I2405 (2026-12-23 siang):
  - Pencarian tanpa `--host` menemukan HP dan menyambung lewat Wi-Fi.
  - Audio: level sesi audio client di laptop 0 → 0,088 saat nada uji HP → 0; tetap 0 saat "Audio laptop" dimatikan; kembali 0,088 sesudah dinyalakan.
  - Kirim file 3 MB: tersimpan di Download HP, MD5 sama.
  - Sambung ulang: jalur Wi-Fi diputus 12 detik (lewat perantara lokal), sesi yang sama pulih dan teks di kolom cari tetap ada.
  - Menu Start tanpa izin overlay: muncul "Menu desktop belum diizinkan", aplikasi HP tidak crash.
  - Latensi setara C++ di kondisi sama (`docs/measurements/r4.md`).
- [x] Clipboard dua arah di HP I2405 berhasil kedua arah (versionCode 31). Versi 30 gagal di Android 17 (`IClipboard.getPrimaryClip unsupported on API 37`); diperbaiki di `ClipboardApi.kt` (`docs/compat.md`). Saklar di HP dikembalikan ke mati.
- [ ] **Belum diuji:** bunyi didengar telinga, speaker HP diam, Wi-Fi laptop benar-benar dimatikan.
- [x] Verifikasi Han (2026-12-23). Tiga hal pada baris "Belum diuji" tidak diuji oleh Claude; Han menyatakan R4 oke.

Catatan:
- Bila aplikasi di HP crash atau di-restart, sesinya hilang; client tetap mencoba sampai 290 detik. Tutup jendela "koneksi terputus" lalu jalankan lagi.
- Bila client dimatikan paksa, HP menahan sesi 5 menit ("HP sedang dipakai laptop lain").
- APK perbaikan menu Start sudah terpasang di HP (2026-12-23 13:35).

### Verifikasi Manual R4 untuk Han

Lewat Wi-Fi (HP dan laptop di jaringan yang sama, aplikasi AirDesk di HP aktif):

```powershell
D:\Proyek-E\lelana\rust\target\x86_64-pc-windows-msvc\release\airdesk-client-rs.exe
```

Lewat USB, bila Wi-Fi bermasalah:

```powershell
foreach ($p in 47800,47801,47802) { adb forward tcp:$p tcp:$p }
```

```powershell
D:\Proyek-E\lelana\rust\target\x86_64-pc-windows-msvc\release\airdesk-client-rs.exe --host 127.0.0.1
```

1. **Audio:** putar video/musik di desktop HP. Suara harus keluar dari laptop saja (speaker HP diam). Klik ikon di pojok kiri judul jendela → matikan "Audio laptop" → suara berhenti di laptop; nyalakan lagi.
2. **Clipboard:** menu judul → "Clipboard dua arah", setujui di HP bila diminta. Salin teks di laptop → tempel di HP (Ctrl+V). Salin di HP → tempel di laptop.
3. **File:** seret satu file ke jendela. Judul menunjukkan persen lalu pesan sukses; file ada di folder Download HP.
4. **Sambung ulang (Wi-Fi):** buka app dan ketik teks, matikan Wi-Fi laptop 10 detik, nyalakan lagi. Desktop kembali dengan teks yang sama. (USB: cabut kabel, pasang lagi, jalankan ulang perintah `adb forward`.)
5. **Daftar HP:** `airdesk-client-rs.exe --list`.
6. **Latensi** (HP dingin, jangan sentuh mouse): ulangi dua perintah pada langkah 4 "Verifikasi Manual R3".

### Jendela menutupi taskbar di I2405 (2026-12-23, diperbaiki)

- Penyebab: ROM di I2405 (Android 17) mengabaikan permintaan freeform per jendela selama layar virtualnya bukan freeform (`am start --windowingMode 5` dan transaksi `makeFreeform`).
- Perbaikan (versionCode 32): bila jendela masih fullscreen, proses hak shell menjadikan layar virtual freeform lalu mencoba lagi. Desktop (tempat taskbar) dipaksa tetap fullscreen. Layar HP tidak diubah.
- Diuji Claude di I2405 (USB, HP terkunci): POS berada di [4,4][1916,1024], desktop [0,0][1920,1080], taskbar terlihat di tangkapan layar virtual. Diulang pada sesi kedua. `assembleDebug`, m7/m8/m9Checks lulus.
- Belum diuji: ubah ukuran/geser/maximize dengan mouse, layar penuh aplikasi (Win+F) lalu kembali, merek lain.
- Ukuran desktop di I2405 dinaikkan dari 160 ke **240 dpi** (`LinkSession.desktopDpi`): di 160 aplikasi POS menggambar header sangat besar. Diuji di HP pada 240: header ringkas, taskbar terlihat. Aplikasi lain ikut membesar; hanya POS yang dibandingkan.
- Catatan: HP ini tidak mencetak `Log.*` proses aplikasi; hanya log proses hak shell yang terlihat.
- Catatan: sesudah pasang APK versi baru, proses hak shell versi lama tidak terganti sendiri dalam ±30 detik (client: `privileged process not connected`); diganti manual lewat `adb`. Belum diselidiki.

**Verifikasi Manual untuk Han** (APK versi 32 sudah terpasang di HP):

1. Buka AirDesk di HP, sambungkan laptop, buka aplikasi POS dan Pengaturan. Harapan: taskbar selalu terlihat.
2. Geser dan ubah ukuran jendela, maximize, minimize, lalu Win+F dan kembali. Harapan: semua bekerja, taskbar kembali.
3. Putuskan lalu sambungkan lagi. Harapan: desktop memenuhi layar, bukan jendela kecil.
4. Bila client menulis `privileged process not connected`, aktifkan Starter lagi dari aplikasi di HP.

## R3 — Client Rust berjendela: video dan input (2026-12-23)

- [x] `video/`: dekode H.264 Media Foundation + DXVA, render D3D11 (video processor, letterbox, BT.709), overlay statistik Direct2D.
- [x] `input/`: mouse, keyboard, teks (AltGr, emoji), grab Win/Alt+Tab, Ctrl kanan (grab, +F layar penuh, +I statistik). Logikanya murni dan diuji.
- [x] `app/`: jendela, layar penuh, bilah navigasi (Kembali/Desktop/Start), bilah atas saat layar penuh, `--stats-csv`, `--duration`.
- [x] `probe.rs`: pengukur latensi (`--probe n`), CSV sama kolomnya dengan C++.
- [x] Client Rust sekarang **membuat identitas sendiri** bila belum ada (pairing pertama tidak perlu client C++ lagi). Formatnya sama dengan C++, jadi keduanya berbagi identitas dan daftar HP.
- [x] Tanpa crate baru (hanya fitur tambahan crate `windows`). Protokol tidak berubah.
- [x] `rust\build.ps1` lulus. Tes termasuk jalur video nyata di GPU laptop ini (1080p, pemotongan 1088, warna, letterbox).
- [x] Tes ujung-ke-ujung lawan HP tiruan (`cargo test -p client-win e2e -- --ignored`): pairing, video, klik, ketikan, 8/8 probe. Angka di `docs/measurements/r3.md` (**bukan** pengukuran HP).
- [x] Perbandingan di HP I2405 (Android 17, USB): p95 Rust 71,7 ms, C++ 85,8 dan 91,9 ms; FPS setara (±58,5). `docs/measurements/r3.md`.
- [ ] Verifikasi Han (sisa daftar di bawah).

### Dicoba di HP I2405 (2026-12-23, oleh Claude)
- Berhasil: pairing (kode sama), sambung ulang tanpa pairing, gambar, klik kiri, roda atas/bawah, ketik huruf/angka/simbol (`Wifi 123 @#_-?` tampil persis), Backspace, Ctrl+A, tombol Kembali di bilah navigasi.
- **Belum diuji:** klik kanan, drag, Ctrl+C/V, Win, Alt+Tab, Ctrl kanan (lepas/F/I), tombol Desktop dan Start, Wi-Fi.
- **Masalah (Android):** tanpa izin "tampil di atas aplikasi lain", membuka menu Start membuat aplikasi HP crash (`DesktopShell.showStartMenu`) dan sesi putus. Berikan izin itu (tombol "Izinkan menu desktop" di aplikasi) sebelum menguji Win/Start.

### Perbaikan crash menu tanpa izin overlay (Android, 2026-12-23)

- Penyebab: menu Start (juga panel cepat, menu klik kanan, bilah layar penuh) adalah jendela overlay. Tanpa izin, `addView` melempar `BadTokenException` dan proses aplikasi mati. `appops set` lewat Starter tidak menempel di iQOO.
- Sekarang semua overlay lewat satu pintu di `DesktopShell.addOverlay`. Tanpa izin, desktop menampilkan jendela penjelasan dengan tombol **Izinkan menu desktop** (`OverlayPermissionActivity`). Layar penuh aplikasi tidak dijalankan tanpa izin. Taskbar tetap tampil walau `allowOverlay` gagal. Protokol tidak berubah.
- `assembleDebug`, m7Checks, m8Checks, m9Checks lulus. Di I2405, APK versionCode 31 (dibangun setelah perbaikan ini) sudah terpasang dan izin overlay terbaca `allow` (2026-12-23 14:22). Uji sebagian oleh Claude (2026-12-23, I2405, USB, ±14:26): izin dimatikan lewat halaman izin di desktop virtual (`appops set` shell tidak menempel), Start diketuk sekali lewat `adb input`; proses tetap hidup (PID sama), buffer crash logcat kosong, video jalan terus. Uji pertama terhenti karena desktop dipakai bersamaan.
- Uji ulang (±14:29–14:33, HP tidak disentuh Han): tanpa izin, **lolos** untuk Start, panel jam, klik kanan ikon taskbar, dan layar penuh aplikasi (lewat hook debug `op fullscreen`, bukan tombol Win+F). Semuanya menampilkan jendela penjelasan, PID tetap. **Nanti saja** menutup; **Izinkan menu desktop** membuka halaman izin di desktop (iQOO menampilkan daftar aplikasi, pilih AirDesk); setelah diizinkan jendela menutup sendiri dan Start terbuka tanpa menyambung ulang.
- Belum diuji: tombol Windows/Win+F dari keyboard laptop.
- Temuan di luar perbaikan ini: di I2405 jendela (penjelasan, POS) tetap mode fullscreen dan menutupi taskbar.

**Verifikasi Manual untuk Han** (HP tersambung USB):

1. Pasang APK baru:

```powershell
adb install -r D:\Proyek-E\lelana\android-host\app\build\outputs\apk\debug\app-debug.apk
```

2. Di HP, **matikan** izin "Tampil di atas aplikasi lain" untuk AirDesk. Buka AirDesk, lalu sambungkan laptop seperti biasa.
3. Dari laptop, tekan Start (taskbar dan tombol Windows), klik area jam/baterai, dan klik kanan ikon aplikasi di taskbar. Harapan: tidak crash, video tetap jalan, muncul jendela "Menu desktop belum diizinkan".
4. Tekan Win+F pada satu aplikasi: aplikasi tidak menjadi layar penuh, penjelasan yang sama muncul.
5. Tekan **Izinkan menu desktop**, aktifkan izinnya, lalu coba lagi Start. Harapan: menu Start terbuka tanpa menyambung ulang. Catat bila halaman izin tidak muncul atau tidak bisa diklik dari laptop; di HP, buka AirDesk lalu tekan "Izinkan menu desktop".
6. Laporkan hasilnya.

Belum ada di client Rust (R5): jendela pemilih HP dan installer. Jendela konsol masih ikut muncul. Suara, clipboard, kirim file, sambung ulang, dan pencarian HP ada di R4 (di atas).

### Verifikasi Manual R3 untuk Han

Kalau daftar HP belum ada (setelah ganti nama), pairing akan diminta otomatis.

1. Pasang APK (HP tersambung USB, debugging aktif; hapus dulu aplikasi LELANA lama), buka AirDesk, aktifkan Starter:

```powershell
adb install -r D:\Proyek-E\lelana\android-host\app\build\outputs\apk\debug\app-debug.apk
```

2. Teruskan port:

```powershell
foreach ($p in 47800,47801,47802) { adb forward tcp:$p tcp:$p }
```

3. Buka desktop. Cocokkan kode, pilih "Percayai laptop ini" di HP:

```powershell
D:\Proyek-E\lelana\rust\target\x86_64-pc-windows-msvc\release\airdesk-client-rs.exe --host 127.0.0.1
```

Periksa: gambar muncul dan warnanya wajar; klik, drag, klik kanan, roda; ketik huruf, angka, simbol; Ctrl+C/Ctrl+V; tombol Win membuka Start; Alt+Tab; Ctrl kanan melepas keyboard; Ctrl kanan+F layar penuh dan kembali; Ctrl kanan+I statistik (catat fps); bilah navigasi kanan; tutup lalu buka lagi tanpa pairing.

4. Latensi (jangan sentuh mouse selama berjalan). Jalankan keduanya di HP yang sama, kondisi sama, dari folder yang sama. Berkas `latency-*.csv` dan ringkasan p50/p95 adalah hasilnya. Client C++ (baseline):

```powershell
cd D:\Proyek-E\lelana\docs\measurements; Start-Process -Wait ..\..\windows-client\build\airdesk-check\airdesk-client.exe -ArgumentList '--host 127.0.0.1 --probe 100'
```

Client Rust:

```powershell
cd D:\Proyek-E\lelana\docs\measurements; ..\..\rust\target\x86_64-pc-windows-msvc\release\airdesk-client-rs.exe --host 127.0.0.1 --probe 100
```

Lulus bila p95 Rust tidak lebih buruk dari p95 C++ (acuan lama 106,6 ms, APK22) dan FPS setara. Kirim ringkasannya atau beri tahu bila berkas CSV sudah ada.

## R2 — Client Rust tanpa tampilan (2026-12-21)

- [x] `client-win` jadi library + biner `lelana-client-rs`. Tanpa crate baru: hanya `windows` (fitur Schannel/Credentials ditambah), thread standar, `std::net`.
- [x] `tls.rs`: TLS 1.3 mutual lewat Schannel (SSPI), port `TlsStream.cpp`: satu pembaca + banyak penulis (`TlsWriter`), pesan pasca-handshake TLS 1.3, sidik jari sertifikat peer. `cert.rs`: sertifikat client dari `client.cer` + kunci CNG "LELANA Link client" (tidak pernah membuat/menimpa identitas asli), plus sertifikat sementara bernama acak untuk tes (kunci dihapus saat dibuang).
- [x] `link/`: `PinPolicy`/`decide_host` (aturan pin sama dengan `checkHost` C++), `LinkClient` (control TLS → HELLO → [pairing] → WELCOME → ATTACH video; thread control/video/ping; RTT + offset jam; GOODBYE hanya bila HP mengiklankan resume). `session.rs` merekam H.264 ke berkas, membuang frame sebelum keyframe pertama.
- [x] CLI: `lelana-client-rs --host <alamat> --out <berkas.h264> [--duration 10] [--fps 60] [--pair] [--data-dir] [--control-port] [--video-port]`. Discovery belum (R4); `--host` wajib. Daftar HP tepercaya hanya ditulis saat pairing berhasil dan dipilih "Percayai"; `last_host` tidak diperbarui di R2.
- [x] Tes loopback (host tiruan TLS 1.3 Schannel, sertifikat sementara): sesi HP tepercaya (tanpa pairing, frame 300 KB lintas rekaman TLS, RTT terukur), pairing penuh lalu disimpan, dan penolakan HP pengganti yang dipin. `rust\build.ps1` lulus (fmt, clippy -D warnings, 40 tes).
- **Belum terbukti: sesi nyata ke iQOO.** `adb devices` kosong saat ini, jadi DoD Han (sesi lewat USB forward memakai kepercayaan C++ tanpa pairing, file H.264 yang bisa diputar) menunggu uji Han di bawah. Tes loopback membuktikan klien Rust cocok dengan dirinya sendiri dan fixture bit-exact; bahwa host Kotlin menerima pesan Rust hanya terbukti di uji ini.

### Verifikasi Manual R2 untuk Han (setelah ganti nama)

1. Di HP: hapus aplikasi LELANA lama. Di laptop: `adb install android-host\app\build\outputs\apk\debug\app-debug.apk`, buka AirDesk, aktifkan Starter.
2. `adb forward tcp:47800 tcp:47800`, `tcp:47801`, dan `tcp:47802`.
3. Pairing dengan client C++: `windows-client\build\airdesk-check\airdesk-client.exe --host 127.0.0.1` (cocokkan kode, pilih Percayai), lalu tutup.
4. `rust\target\x86_64-pc-windows-msvc\debug\airdesk-client-rs.exe --host 127.0.0.1 --out hasil.h264 --duration 10`
5. Harapan: tanpa diminta pairing, "selesai: ... frame", dan `hasil.h264` bisa diputar.

## R1 — Crate protokol dan keamanan (2026-12-21)
- [x] `link-proto` (tanpa dependensi, tanpa `unsafe`): semua pesan control v1 + M7–M9 (HELLO…GOODBYE, clipboard, resume), framing ≤65536, ATTACH, header video (≤16 MiB) dan audio (seketat `ParseAudioHeader`), config Opus, file drop (validasi nama/ukuran, balasan ≤1024). Field opsional di akhir payload dan tipe tak dikenal diperlakukan seperti host/client lama. 17 tes unit.
- [x] `link-security` (crate `windows`, `unsafe` hanya di `win.rs`): SHA-256/RNG CNG, hex, komitmen + kode pairing, trust store DPAPI (entropy dan format teks sama dengan C++; penyimpanan Rust lewat berkas sementara + rename), pembacaan identitas `client.cer` + pencocokan kunci CNG "LELANA Link client" (hanya baca; pembuatan identitas di R2). 10 tes unit + tes fixture. Regresi `TrustStoreTest.cpp` diport.
- [x] Fixture C++ (`rust/fixtures/cpp.txt`, 26 entri) dibuat oleh `rust/fixtures/gen/cpp_fixtures.cpp` yang memakai `Protocol.h`/`Crypto.cpp` asli. Semua pesan client, ATTACH, file drop, SHA-256, komitmen dan kode pairing **cocok bit per bit** dengan Rust.
- [x] Data nyata laptop ini: `generate.ps1 -CompareLocal` → identitas dan 1 HP tepercaya terbaca **identik** oleh C++ dan Rust; kunci CNG cocok dengan sertifikat. Berkas `%LOCALAPPDATA%\LELANA` tidak berubah (diperiksa ukuran + waktu ubah). Laptop ini tidak perlu pairing ulang saat pindah ke client Rust.
- [x] Fixture Kotlin (`rust/fixtures/kotlin.txt`, 19 entri) dibuat oleh `R1Fixtures.kt` yang memakai helper asli host (`LinkProtocol`, `writeControlMessage`, `PairingCode`, `VideoPacket`, `AudioWire`) lewat `gradlew :app:r1Fixtures`, tanpa HP. WELCOME, ERROR, PAIRING_REQUIRED, PAIR_REVEAL/RESULT, PONG, PROBE_ACK, STATS, clipboard, header video/audio, config audio, dan balasan file **cocok bit per bit** dengan Rust. Komitmen dan kode pairing Kotlin = C++ = Rust.
- [x] Gradle: lisensi Build-Tools 35 tidak diterima di laptop ini, jadi `buildToolsVersion = "36.0.0"` (sudah terpasang) ditambahkan di `app`, `aidl`, `privileged` `build.gradle.kts` atas persetujuan Han. Build debug dan unit-test Kotlin tetap terkompilasi. Peringatan lisensi Platform-Tools hanya peringatan. APK **belum** dibangun/dipasang ulang dengan perubahan ini.
- [x] `rust\build.ps1` lulus penuh: fmt, clippy -D warnings, 32 tes (17 + 4 fixture + 10 + 1), build.
- **R1 selesai (DoD: semua fixture cocok bit per bit, PROTOCOL.md tidak berubah).** Batas bukti: fixture hanya menguji *encoding* tiap sisi dan decoding Rust terhadapnya; decoding oleh host Kotlin atas pesan Rust baru teruji di R2 (sesi nyata ke iQOO). Fixture dibuat ulang hanya bila protokol berubah (`rust\fixtures\generate.ps1`). Berikutnya R2.
- Catatan: `windows` membawa dependensi build proc-macro (syn/quote/proc-macro2/unicode-ident); dicatat di NOTICE.

## R0 — Persiapan Rust (2026-12-21)
- [x] Cargo workspace `rust/`: `link-proto`, `link-security`, `client-win` (bin `lelana-client-rs`), `relay` (bin `lelana-relay`). Toolchain dikunci di `rust/rust-toolchain.toml` (1.100.0 MSVC + clippy/rustfmt). Belum ada crate pihak ketiga.
- [x] `rust/build.ps1`: fmt --check, clippy -D warnings, test, build. `rust/target/` di `.gitignore`. NOTICE mencatat crate yang disetujui.
- [x] fmt dan clippy lulus.
- [x] Blocker Build Tools selesai (2026-12-21): Han memperbaiki workload "Desktop development with C++" di Build Tools 2026. vswhere kembali menemukan VC Tools; `vcvars64.bat` ada; MSVC 14.50.35717 dan 14.52.37025 berisi link.exe.
- [x] `rust\build.ps1` lulus penuh dengan target `x86_64-pc-windows-msvc`: fmt, clippy -D warnings, test (1 tes `link-proto`), build. `lelana-client-rs.exe` dan `lelana-relay.exe` berjalan.
- [x] Client C++ masih bisa dibangun: `windows-client\build.ps1 -Tests -BuildName r0-check` → CTest 4/4 lulus, dijalankan 5 kali berturut-turut. Catatan: run pertama (build bersih, ±6 menit) berakhir "Build failed", tetapi outputnya tersaring sehingga penyebabnya (kompilasi atau tes) tidak terlihat dan tidak dapat direproduksi. Bila muncul lagi, simpan log lengkapnya.
- **R0 selesai.** Berikutnya R1 (crate protokol + keamanan, fixture bit per bit, membaca trust store C++). Uji M9 minimal Han tetap terbuka dan dibutuhkan sebelum R3 ditutup.

## Usulan penggabungan AirDesk + Rust (2026-12-21)
- Han meminta AirDesk dan LELANA digabung serta dimigrasikan ke Rust. Rencana di `docs/MERGE-PLAN.md`. **ADR-018 Accepted**; D1–D7 disetujui sesuai usulan. PLAN.md §1, CLAUDE.md, dan AGENTS.md sudah diperbarui.
- Kerangka Rust ada sejak R0 (lihat di atas). Client C++ dibekukan (hanya perbaikan kritis) sampai paritas R5. AirDesk dibekukan sebagai referensi.

## Koneksi USB iQOO (2026-12-05)

- iQOO I2401 terdeteksi lewat USB debugging. Port lokal Lelana Link 47800–47802 diteruskan ke HP, lalu client membuka workspace terenkripsi lewat `127.0.0.1`. Judul Windows menampilkan I2401 dan log HP mencatat sesi aktif. Han mengonfirmasi workspace sudah berjalan.
- Verifikasi Manual Han untuk mengulang sesi USB: sambungkan iQOO, buka Lelana di HP, lalu gunakan alamat `127.0.0.1` di client Windows selama forward USB aktif. Koneksi Wi-Fi dan penerimaan M9 tetap terbuka.

## Prioritas UI dan koneksi terbaru (Han, 2026-11-03)
- Han mendahulukan UI Windows/mobile, menegaskan Windows tetap C++ native. ADR-016/017. Windows kini GUI tanpa terminal: pemilih HP, discovery worker, alamat manual, audio/fullscreen/FPS, pairing ulang eksplisit, kembali ke layar awal setelah sesi. Pemilihan HP tersimpan mengikat fingerprint; uji nyata memilih Redmi pada forward iQOO ditolak dengan pesan identitas berbeda. Bukan persetujuan menutup M9.
- Mobile direstrukturisasi menjadi Koneksi/Pengaturan/Bantuan. Han menolak desain awal/editorial dan font/navbar yang sulit dibaca. **APK29 terpasang** dengan bobot font variabel diperbaiki, body≥14sp, judul fungsional, navbar ikon+label, scroll tiap halaman terpisah. Penerimaan visual Han **masih terbuka**. Font Outfit/Manrope offline berlisensi OFL, NOTICE dan ADR-017.
- **Audio nada uji lolos manual Han: “Laptop saja”.** Akar kegagalan: createPackageContext(shell) masih memberi opPackageName/attribution `android` pada UID2000. ShellContext membetulkan menjadi com.android.shell; probe AudioRecord berhasil dan client nyata Audio laptop aktif. A/V<150ms, YouTube30menit, stop/restart panjang, serta FPS sebelum/saat audio belum diterima. Detail `docs/measurements/m9-ui-audio.md`.
- **APK30 sudah terpasang** setelah USB kembali tersedia sebentar. JVM m9Checks lulus termasuk transisi notifikasi. Bug notifikasi statis diperbaiki mengikuti LinkState/Starter; perubahan notifikasi saat sesi nyata **belum terverifikasi** karena akses jaringan timeout dan USB hilang lagi sebelum uji sesi dimulai. Halaman Wireless debugging sudah dibaca sendiri:192.168.x.x:44847 (port dapat berubah). adb connect ke endpoint tersebut juga timeout10060, meski ss menunjukkan port44847/47800–47802 listening.
- Wi-Fi10060 masih terbuka. Uji preferred-band sementara atas izin Han: registry kembali ke nilai2/prefer5GHz, tetapi sambungan uji tetap5GHz, sehingga uji sama-band tidak valid. Setelah restart Windows memilih WiFi-Lain. Pemulihan ke SSID awal WiFi-Uji diminta, tetapi WLAN event8002 menyebut jaringan tidak tersedia, lalu auto kembali WiFi-Lain. Jangan klaim seluruh jaringan sudah pulih atau menyimpulkan router pasti memblokir antarband.
- Windows final menampilkan kegagalan koneksi langsung di layar awal dengan petunjuk yang jelas, bukan popup WSA pada alur GUI; uji timeout nyata lolos. CTest4/4 final dan package gates lulus. Installer unsigned terbaru pada out/0.9.0-m9, SHA25605e010772e5e27c2014beb562faa024fbac148cc534f04e59caacd4b4ea30098. CLI tetap menyimpan detail asli; TLS/pairing tidak dilonggarkan.

### Verifikasi Manual UI/koneksi untuk Han
Pemeriksaan lanjutan: laptop sudah kembali ke SSID WiFi-Uji/5GHz; HP dikonfirmasi pada SSID yang sama/2,4GHz. Endpoint Wireless debugging192.168.x.x:44847 dibaca langsung dari Settings HP, tetapi direct adb connect juga timeout. Ping HP→laptop192.168.x.x gagal2/2. APK30 terpasang; jangan menyamakan notifikasi menunggu saat belum ada sesi dengan bukti observer masih rusak. Uji band kedua dengan Restart-NetAdapter **tidak berjalan**: permintaan admin berakhir dibatalkan. Tidak ada proses admin tertunda atau perubahan band tambahan. Alternatif berikut: jaringan/hotspot bersama yang mengizinkan komunikasi antarperangkat, atau uji adaptor lanjutan setelah persetujuan admin baru.

Gunakan aplikasi Windows GUI terbaru, pilih iQOO yang benar, lalu Buka workspace. Pada mobile, cek ketiga tab dan keterbacaan teks/navbar. Setelah APK30 terpasang, notifikasi harus berubah menunggu→terhubung saat sesi masuk, recovery saat putus tak terduga, lalu menunggu saat ditutup normal. Jangan menyebut notifikasi lolos hanya dari JVM. Untuk Wireless debugging, kedua perangkat harus saling terjangkau; IP:port connect berbeda dari port dialog pairing. Jangan memasukkan ADB ke distribusi produk.

## Checklist M9 (2026-11-03)
- [x] Implementasi resume desktop TLS: HELLO flag bit1 + resume id, capability bit3, lease5menit hanya laptop masih dipercaya, heartbeat5detik, GOODBYE untuk tutup eksplisit. Grace dihentikan pada revoke/stop; fingerprint dan id salah tidak diterima. Control WELCOME mendahului pesan async.
- [x] Windows mencoba alamat dan identitas HP yang sama, jendela recovery dapat ditutup; jendela video dibuat ulang setelah berhasil. CSV ditambah tanpa menimpa segmen sebelumnya; pilihan audio dipertahankan. Clipboard perlu diaktifkan ulang dan file harus dikirim ulang. Restart HP/app atau perubahan IP belum didukung untuk resume.
- [x] Thermal bitrate75/50/25% pada moderate/severe/critical, min1Mbps; recovery setelah30detik lebih rendah. Hint Surface FPS60/30/15 sesuai batas awal, **bukan jaminan pembatasan FPS**. Pesan thermal terlihat pada HP/log.
- [x] Panduan baterai Samsung/Xiaomi/Oppo/vivo-iQOO dan fallback umum, tombol pengaturan publik tanpa mengubah setting otomatis. Read-only health logger PowerShell; matriks penerimaan di `docs/m9-test-matrix.md`.
- [x] Build Windows/Android, CTest4/4 lulus (resume client nyata dengan mock loopback, termasuk heartbeat loss), JVM m7Checks/m8Checks/m9Checks lulus. APK **0.9.0-m9 versionCode21**; Starter mengganti daemon. Lihat `docs/measurements/m9.md` untuk batas bukti.
- [ ] Resume setelah Wi-Fi putus10detik pada iQOO, penolakan resume/revoke, lease expiry dan cleanup display.
- [ ] FPS/latency/thermal/baterai sebelum/sesudah di HP; sesi2jam, tiga merek, versi Android/laptop kedua sesuai matriks.
- [x] Kandidat installer Windows per pengguna (ADR-014), shortcut Start Menu, uninstall HKCU yang mempertahankan pairing; Release runtime statis. Uji paket otomatis lulus; instalasi interaktif/laptop kedua belum diuji. Panduan `docs/windows-distribution.md`.
- [ ] Semua verifikasi M6–M8 termasuk clipboard/file/audio nyata dan A/V<150ms. Distribusi belum diterima: uji install/upgrade/uninstall dan signing masih terbuka.
- [x] iQOO: Starter produk berhasil pairing dan terhubung shell (hiddenApiErrors0), TLS USB dan koneksi ulang tanpa pairing berhasil. Nama trust/judul berubah menjadi I2401, dikonfirmasi Han.
- [x] Perbaikan rotasi portrait APK22 (ADR-015): target debug mereproduksi rotation3/1080×1920; kebijakan desktop tetap menghasilkan rotation0/1920×1080 dengan app608×1080 tegak, klik Windows diterima. Aplikasi nyata masih menunggu Han.
- [ ] Gap nyata iQOO: AudioRecord tidak dapat dibuat, latency USB APK21→22 p95 109,7→106,6ms (belum<80ms), Wi-Fi sempat tersambung lalu heartbeat loss. Ini bukan hasil lulus penerimaan.
- M9/Phase1 **belum selesai**. APK22 terpasang. Jangan menandai penerimaan selesai berdasarkan build lokal.

### Verifikasi Manual M9 untuk Han
Update perangkat 2026-11-03: iQOO I2401/vivo, Android16 API36, ROM PD2408GF_EX_A_16.1.24.1.W20. Upgrade in-place18→21→22 sukses. Han menyelesaikan Starter, UID2000 terhubung tanpa hidden API errors pada probe awal. TLS USB pairing ulang dan reconnect tanpa pairing berhasil; nama I2401 dikonfirmasi Han. APK22 memperbaiki rotasi desktop (ADR-015), target portrait tegak dan satu klik Windows berhasil. Buka kembali aplikasi portrait yang tadi menyamping dan coba mode tablet/fullscreen serta klik; aplikasi boleh memakai ruang kosong samping, tetapi tidak boleh berputar. Jangan melakukan transaksi bank untuk verifikasi. Audio gagal `Cannot create AudioRecord`, clipboard/file/resume10detik belum diuji. Detail pengukuran ada di measurements/m9.md.

Installer kandidat lokal: `windows-client/out/0.9.0-m9/lelana-setup-0.9.0-m9-x64.exe`. Ikuti `docs/windows-distribution.md`: pasang tanpa admin, buka dari Start Menu, uji pemasangan ulang dan uninstall dengan pairing tetap tersimpan. Paket unsigned, belum rilis publik. Windows Release tidak berubah pada perbaikan Android22.

Sambungkan iQOO dan buka Lelana. Pasang APK21 lalu sambungkan client terbaru lewat TLS Wi-Fi sebagai laptop dipercaya. Buka beberapa app dan ketik teks, matikan Wi-Fi laptop10detik lalu nyalakan: desktop harus kembali pada session/display/layout/teks yang sama. Tutup jendela recovery bila ingin membatalkan. Jangan memakai tombol Tutup client sebagai simulasi putus karena itu mengakhiri sesi. Langkah lengkap, pengukuran, dan batas ada di `docs/measurements/m9.md`; isi matriks sebelum menutup M9.

## Checklist M8 (2026-11-03)
- [x] Probe Windows nyata: 1 `Microsoft Opus Audio Decoder MFT`, endpoint playback tersedia. Tidak menambah dependensi.
- [x] Capture REMOTE_SUBMIX PCM16 stereo 48 kHz di daemon shell, pipe PFD bertimestamp, Binder lifetime token dan stop berdasarkan token. Wrapper context/constructor dengan kegagalan jelas; tidak menangkap mikrofon.
- [x] Encoder Opus MediaCodec 128 kb/s di proses aplikasi; TLS audio terpisah pada 47802 dengan ATTACH stream 3 dan fingerprint/session yang sama. Capability WELCOME bit2; port audio gagal dibuka tidak menghalangi desktop.
- [x] Client Windows: decoder Media Foundation, WASAPI shared mode 48 kHz float stereo (konversi endpoint oleh OS), antrean 60 ms, buang paket terlambat berdasarkan offset PING/PONG. Error audio tidak menutup video/input.
- [x] Sakelar audio HP dan menu jendela Windows. Capture berhenti saat EOF audio, sakelar HP mati, sesi ditutup, atau app mati. AIDL 21/22, versionCode 20 (0.8.0-m8); Starter mengganti daemon lama.
- [x] Build Android debug dan Windows RelWithDebInfo. CTest 3/3 lulus: Opus → 19.200 float samples hening, output 48.000 stereo frames hening melalui WASAPI, serta regresi trust/file. JVM m7Checks/m8Checks lulus. Detail `docs/measurements/m8.md`.
- [ ] Capture dan encoder nyata di iQOO; uji YouTube Chrome, volume/mute, stop/restart audio, pemulihan speaker HP.
- [ ] DoD: suara terdengar di laptop, selisih A/V <150 ms; ukur FPS/latency sebelum dan saat audio aktif. Belum terukur: tidak ada HP pada `adb devices -l`.
- APK baru belum dipasang ke HP. M8 belum selesai; jangan menganggap fitur terverifikasi hanya karena build/uji lokal lulus. Verifikasi M6/M7 tetap diperlukan sebelum rilis.

### Verifikasi Manual M8 untuk Han
1. Sambungkan iQOO, pasang APK `android-host/app/build/outputs/apk/debug/app-debug.apk` (versionCode 20), buka Lelana dan pastikan Starter mengganti daemon.
2. Untuk pengujian USB, tambahkan forward **47802** selain 47800/47801 ke serial iQOO. Jalur produk tetap TLS Wi-Fi; USB/ADB hanya pengujian.
3. Buka client Windows terbaru, pastikan sakelar **Kirim suara perangkat** di HP aktif. Buka Chrome/YouTube di desktop Android, putar video. Status Windows harus Audio laptop aktif dan suara terdengar di speaker laptop.
4. Dari klik kanan judul Windows, matikan **Audio laptop**: suara laptop berhenti, desktop tetap bekerja. Nyalakan kembali setelah sekitar satu detik. Ulangi dengan sakelar HP (setelah dinyalakan kembali di HP, restart audio melalui menu Windows).
5. Tutup client: capture harus berhenti dan suara HP kembali sesuai perilaku ROM. Laporkan status/error yang tampil. Rekam hasil uji sinkronisasi sesuai `docs/measurements/m8.md` sebelum menutup M8.

## Checklist M7 (2026-11-02)
- [x] Protokol kompatibel v1: capability WELCOME, clipboard enable/text/state, ATTACH stream file terpisah pada port 47801, session/fingerprint sama (ADR-011).
- [x] Clipboard dua arah dengan izin kedua sisi dan default nonaktif; worker 500 ms di Android, worker pengiriman di Windows. Clipboard awal dan fallback input sementara tidak diekspor. Error API menonaktifkan fitur dengan pesan; desktop tetap berjalan.
- [x] Windows: menu jendela untuk clipboard, drag/drop file, antrean maksimal 16, progres judul; socket file dibatasi sekitar 8 MiB/s dan timeout 15 s.
- [x] Android: kartu Clipboard dan file; shell wrapper IClipboard dengan error untuk signature tidak didukung; AIDL 19/20, APK 0.7.0-m7 (versionCode 19). MediaStore Downloads pending, validasi nama/ukuran/chunk, bersihkan parsial dan pemulihan pending setelah restart.
- [x] Build Windows RelWithDebInfo dan Android debug; regresi native 2/2, termasuk pengiriman loopback 100 MiB terverifikasi (12,5049 s, 7,99687 MiB/s). Uji JVM clipboard/protokol lulus. Detail `docs/measurements/m7.md`.
- [ ] Verifikasi langsung iQOO: wrapper clipboard, izin, file Download utuh, pembatalan transfer, serta clipboard dua arah pada aplikasi nyata.
- [ ] DoD: transfer 100 MB bersamaan dengan video tanpa mengganggu kelancaran; perbandingan FPS/RTT/latency sebelum dan saat transfer.
- Blocker verifikasi: ADB berjalan di luar sandbox, tetapi daftar perangkat kosong. APK baru belum dipasang ke iQOO. Build dan uji lokal tidak berarti DoD M7 selesai; jangan mulai M8 sebelum hasil Han.

### Verifikasi Manual M7 untuk Han
Sambungkan iQOO dan buka Lelana. Pasang APK `android-host/app/build/outputs/apk/debug/app-debug.apk` (versionCode 19), lalu gunakan client `windows-client/build/RelWithDebInfo/lelana-client.exe`. Aktifkan Clipboard dua arah di kartu HP dan menu judul Windows. Salin teks Unicode, tunggu sekitar satu detik, lalu paste di kedua arah; matikan sakelar dan pastikan sinkronisasi berhenti. Seret file 100 MiB ke client sambil video bergerak; tunggu Tersimpan di Download, cocokkan ukuran/hash, dan catat gangguan gambar/input. Langkah pengukuran lengkap ada di `docs/measurements/m7.md`. Laporkan hasil sebelum penutupan M7. Verifikasi nama iQOO serta DoD M6 tetap diperlukan.

## Evaluasi pengalaman pengguna (Han, 2026-11-02)
- Han melaporkan label Xiaomi saat memakai iQOO, UI Android sulit digunakan, dan peluncuran Windows masih memerlukan terminal. M6 tetap aktif; belum ada perubahan kode atau persetujuan menutup milestone.
- Investigasi nama Windows: `TrustStore::FindByHost` mengambil entri pertama untuk alamat yang sama. Beberapa HP uji memakai `127.0.0.1`; `App::PrepareConnection` mengambil nama dari alamat itu dan setelah TLS `App::Run` dapat menulis nama tersebut ke entri fingerprint HP yang sebenarnya. Log lokal `logs/iqoo/client-usb-pair.log` menyebut pairing dengan `I2401`. Mekanisme salah nama di Windows ditemukan; lokasi label yang dilihat Han belum dikonfirmasi. Jangan menyimpulkan laporan kemampuan Android salah dari temuan Windows ini.
- Pemeriksaan perangkat langsung belum berhasil: ADB lokal gagal memulai server (`could not read ok from ADB Server`).
- Perbaikan yang diperlukan di M6: gunakan identitas sertifikat HP untuk memilih nama setelah TLS, hindari menimpa nama berdasarkan alamat bersama. Perlu reproduksi dan verifikasi sebelum dinyatakan diperbaiki.
- PLAN mengizinkan CLI di Phase 1; UI Windows lengkap masuk Phase 2. Onboarding optimasi baterai masuk M9. Keluhan alur Android dicatat sebagai kebutuhan perbaikan pengalaman pengguna; belum ada redesign.
- Sisa estimasi PLAN setelah M6: M7 dua minggu, M8 satu–dua minggu, M9 dua minggu (total lima–enam minggu kerja, belum termasuk penutupan M6 dan Phase 2). Ini estimasi perencanaan, bukan tanggal rilis yang sudah terikat jadwal.

### Verifikasi Manual label perangkat (Han)
Catat apakah Xiaomi muncul di judul/dialog client Windows atau di halaman Android. Setelah perbaikan tersedia, sambungkan iQOO memakai alamat USB yang sebelumnya dipakai Redmi; judul harus menunjukkan iQOO/I2401, koneksi ulang harus mempertahankan nama yang benar, dan pemeriksaan sertifikat tetap berlaku. M6 tidak ditandai selesai sebelum hasil Han.

## Tahap 1 — Perbaikan nama client Windows (2026-11-02)
- Han meminta penyelesaian bertahap. Perbaikan pertama dibatasi pada identitas/nama perangkat di M6.
- Client kini memilih nama berdasarkan fingerprint sertifikat setelah TLS; `TrustStore::RememberConnection` hanya memperbarui alamat entri tersebut. Nama dari pencarian alamat/discovery tidak lagi menimpa nama tersimpan. Format trust store dan pemeriksaan sertifikat tidak berubah.
- `--pair` kini meminta pairing walau fingerprint sudah dikenal, agar nama yang telanjur salah diperbarui dari HP. Nama pairing Izinkan sekali berlaku pada sesi itu tanpa disimpan.
- Build MSVC RelWithDebInfo dan CTest `trust-store-shared-address` lulus (1/1): dua HP pada localhost, pindah alamat Wi-Fi, identitas tak dikenal tidak ditambahkan, dan nama hasil pairing dipertahankan. Uji hanya memakai data memori, tidak mengubah trust store atau kunci Han.
- Build awal di sandbox gagal C1902 (program database manager mismatch); build di luar sandbox berhasil. ADB di luar sandbox dapat berjalan tetapi tidak mendeteksi HP. Belum ada verifikasi langsung iQOO; APK Android tidak berubah.
- Artefak: `windows-client/build/RelWithDebInfo/lelana-client.exe`. M6 tetap terbuka. UI Android dan UI Windows lengkap belum dikerjakan pada tahap ini.

### Verifikasi Manual tahap 1 (Han)
1. Sambungkan iQOO dan buka Lelana. Untuk USB pengujian, pastikan ADB mendeteksi iQOO dan forward port 47800/47801 mengarah ke perangkat itu (lihat panduan pengguna).
2. Jika nama tersimpan sudah salah, jalankan client terbaru dengan `--host 127.0.0.1 --pair` sekali. Cocokkan kode di Windows dan HP, lalu pilih Percayai laptop ini. Judul/dialog harus memakai nama HP saat ini (misalnya I2401), bukan Xiaomi. Untuk Wi-Fi, gunakan IP iQOO sebagai host.
3. Tutup dan buka ulang tanpa `--pair` ke alamat yang sama: judul harus tetap benar dan tersambung tanpa pairing ulang. Laporkan hasil. M6 tetap menunggu verifikasi seluruh DoD.

## Checklist M6
- [x] HP: identitas Keystore (EC P-256), server TLS 1.3 mTLS di port 47800/47801, NSD `_lelana._tcp`. Server menyala bersama HostService (boot / app dibuka).
- [x] HP: pairing numeric comparison (komitmen nonce, ADR-009) + layar & notifikasi Percayai / Izinkan sekali / Tolak.
- [x] HP: kartu "Laptop tepercaya" + Cabut (memutus sesi berjalan).
- [x] Laptop: identitas CNG + Schannel TLS 1.3, discovery DNS-SD, dialog kode Ya/Tidak, trust store DPAPI, `--list`, `--forget`, `--pair`.
- [x] Jalur tanpa TLS: HP hanya build debug + `--insecure-dev`; laptop hanya bila `LELANA_DEV_BUILD` dan bukan konfigurasi Release.
- [x] `protocol/PROTOCOL.md` v1.
- [x] Ukur dampak TLS: tidak terukur (p50 53–54 ms TLS vs 48–56 ms tanpa TLS, 60 fps). `docs/measurements/m6.md`.
- [ ] DoD (menunggu Han): laptop menemukan HP sendiri, pairing < 30 detik, koneksi berikutnya otomatis; laptop dicabut ditolak; sertifikat beda ditolak.

Diuji Claude (2026-09-28, Fold5, lewat Wi-Fi):
- Pairing client C++ → layar pairing di HP → "Percayai" (ditekan Han) → sesi video TLS jalan. Koneksi berikutnya langsung tanpa pairing.
- Tanpa `--host`: laptop menemukan "Z Fold5 milik Handika" lewat DNS-SD (trusted) dan tersambung.
- Uji negatif sisi HP (skrip uji): sertifikat lain → diminta pairing (laptop jawab "Tidak" → putus); tanpa sertifikat → ditolak TLS (`certificate required`).
- Belum diuji: Cabut dari HP, sertifikat HP berbeda di sisi laptop (lihat Verifikasi Manual).

Temuan perangkat kedua (Han, 2026-09-30): Redmi Pad 2 (Android 16, HyperOS 3.0) ditemukan lewat DNS-SD dan sesi TLS/video tersambung. Task Laksa benar-benar freeform di layar virtual 1920×1080, tetapi HyperOS tidak menampilkan pegangan geser; geseran ADB pada area caption tidak memindahkan task. `resizeTask` dapat memindahkannya. Pada 160 dpi isi Laksa terlalu kecil; uji sementara 240 dpi menghasilkan tata letak dua kolom terpotong, sedangkan 288 dpi lebih terbaca tetapi formulir perlu ruang/scroll. Perubahan DPI lewat `wm density -d` hanya untuk sesi uji, belum menjadi pengaturan produk. Saat Pengaturan HyperOS fullscreen berada di depan desktop, taskbar tertutup; `setWindowingMode(FREEFORM)` tidak mengubah modenya. Menyembunyikan task Pengaturan memulihkan desktop/taskbar.

Build debug app dengan Alt kiri + tarik untuk menggeser task freeform sudah dibuat dan dipasang di Redmi; Verifikasi Manual Han masih menunggu. Jangan anggap dukungan pengaturan jendela atau skala Redmi sudah lolos. Uji input otomatis dihentikan saat jendela client kehilangan fokus dan sempat meninggalkan Alt tertahan di Windows; tombol sudah dilepas dan Han mengonfirmasi pengetikan normal. `tools/scripts/m4-drive.ps1` kini melepas Alt/mouse di `finally`.

Perbaikan lanjutan (ADR-010, 2026-09-30): gerak Alt+tarik dibatasi agar tidak berebut posisi dengan penjaga taskbar; build Android terbaru memilih 288 dpi hanya pada Redmi Pad 2. Client Windows terbaru punya rel navigasi **di luar jendela video** dengan tiga tombol ikon SVG (Kembali / Desktop / Start); `SHOW_DESKTOP` memakai pesan control 0x0042. Build Android dan Windows berhasil; sesi Redmi terbaru tersambung via USB debug (ADB forward) pada 1920×1080 @ 288 dpi. Posisi rel diverifikasi pada Windows: tepi jendela video x=1060, awal rel x=1065; ketiga ikon terlihat di tangkapan uji. Menunggu Han memastikan tombol bisa diklik, Alt+tarik stabil, serta tampilan app. Wi-Fi Redmi sempat timeout walau server TLS mendengarkan; USB hanya jalur uji, bukan produk.

Bug Back berulang (2026-09-30): log `wm_finish_activity` Redmi menunjukkan aplikasi terakhir selesai pukul 23:18:34.154, lalu `DesktopActivity` juga selesai sebagai `app-request` pada 23:18:34.260. Setelah itu display virtual kosong/hitam. `DesktopActivity` sekarang mendaftarkan `OnBackInvokedCallback` pada Android 13+ agar Back di desktop tidak menutupnya; `onBackPressed` tetap menangani Android lama. APK debug berhasil dibangun. **Belum terpasang/teruji di Redmi:** `adb install -r` ditolak perangkat dengan `INSTALL_FAILED_USER_RESTRICTED: Install canceled by user`. M6 tetap terbuka.

Uji Fold5 (2026-10-01): APK perbaikan terpasang lewat USB setelah port Wireless debugging yang diumumkan Fold5 menolak koneksi (port TLS kosong pada `getprop`). Sesi client debug 1920×1080 @ 160 dpi tersambung. Back dari rel client menutup `InputTestActivity`; tiga Back tambahan membiarkan `DesktopActivity` tetap aktif dan fokus. Log event tidak mencatat `wm_finish_activity` untuk desktop. **Masih menunggu Han memastikan wallpaper/taskbar terlihat di jendela laptop.** Redmi belum teruji dengan APK ini.

Update Fold5 (2026-10-01): LELANA normal telah dijalankan lewat TLS Wi-Fi ke `192.168.x.x`, sesi 1920×1080 tersambung. Penolakan ADB nirkabel terbukti berasal dari Android: setelah `adb_wifi_enabled=1`, adbd sempat membuka port 38771, lalu Android mengembalikan setting ke 0 dan menampilkan `WifiDebuggingActivity` untuk izin jaringan. Dialog belum disetujui Han. Lelana Starter kini memeriksa setting setelah 500 ms dan memberi pesan agar dialog jaringan disetujui; APK perubahan pesan berhasil dibangun dan dipasang lewat USB. Client normal dijalankan kembali dan TLS tersambung (session 263192519, display 13); Wireless debugging tetap mati sampai izin jaringan diberikan.

Laporan Han: POS Hitachi tampil dengan teks/tombol saling tumpang tindih saat aplikasi memenuhi layar. Pada Fold5 display virtual 11, POS adalah task freeform 1912×1020 pada 160 dpi (sekitar 1912 dp lebar). Uji sementara `wm density 288 -d 11` membuat konfigurasi app 1062 dp lebar; tampilan live yang tertangkap menunjukkan label/tombol lebih teratur. Sesi baru pada display 13 juga diberi override 288 dpi agar Han dapat menilai POS dalam layar penuh. Ini **hanya override sesi**, belum menjadi default produk. Menunggu Han menilai tampilan penuh dan aplikasi lain sebelum memilih DPI; pengukuran ada di `docs/measurements/m6-fold5-pos.md`.

### Verifikasi Manual bug Back (Han)
Pada client Fold5 yang sudah terbuka, pastikan desktop dan taskbar terlihat setelah Back berulang. Buka satu aplikasi dari Start, tutup dengan Back, lalu tekan Back tiga kali lagi; layar tidak boleh hitam. Kirim hasilnya ke Codex.

Saat Redmi mengizinkan pemasangan lewat USB, dari PowerShell di `D:\lelana` jalankan `adb install -r .\android-host\app\build\outputs\apk\debug\app-debug.apk` dan setujui permintaan pemasangan pada Redmi jika muncul. Sambungkan kembali client. Buka satu aplikasi dari Start, tekan Kembali sampai aplikasinya tertutup, lalu tekan Kembali lagi 3 kali. Desktop dan taskbar harus tetap terlihat; tombol Desktop dan Start harus tetap berfungsi. Laporkan jika kembali hitam. Jangan tandai verifikasi ini selesai sebelum hasil Han.

### Verifikasi Manual tambahan Redmi (ADR-010)
Pada client Redmi yang sedang terbuka, rel ikon ada di **luar sisi kanan bingkai video**: panah = Kembali, rumah = Desktop, empat kotak = Start. Buka Pengaturan lalu klik ketiganya secara bergantian; Kembali harus mundur satu halaman, Desktop harus menampilkan desktop, Start harus membuka daftar aplikasi. Alt kiri + tarik Laksa lalu lepaskan; posisi harus berhenti dan taskbar tetap tampak. Laporkan tombol/gerak yang gagal dan tangkapan layar bila tata letak Laksa masih tidak pas. Jangan tandai M6 selesai sebelum hasil Han.

## Verifikasi Manual untuk Han (M6)
Build terpasang di HP (versionCode 18, 0.6.0-m6). **Laptop harus di Wi-Fi yang sama dengan HP** (sebaiknya "WiFi-Uji"; di "WiFi-Lain" pencarian otomatis bisa tidak jalan karena beda SSID).
1. Buka app LELANA di HP. Kartu **Lelana Link**: "Aktif dan terenkripsi". Kartu **Laptop tepercaya** berisi "UNNAMED" (laptop ini, dari uji Claude) dan **"pytest"** (skrip uji Claude).
2. **Uji cabut:** tekan **Cabut** pada "pytest" → hilang dari daftar.
3. Di laptop (PowerShell, dari `D:\lelana`), tanpa alamat IP:
   `.\windows-client\build\RelWithDebInfo\lelana-client.exe`
   Harus langsung tersambung (tanpa kode). Tutup jendelanya.
4. **Uji pairing dari awal:** di HP, **Cabut** "UNNAMED". Jalankan lagi perintah langkah 3 dan hitung waktunya: laptop menampilkan kode, HP menampilkan kode yang sama → tekan **Ya** di laptop, **Percayai laptop ini** di HP. Target < 30 detik sampai desktop tampil.
5. Jalankan lagi langkah 3: harus langsung tersambung (koneksi berikutnya otomatis).
6. **Uji tolak:** Cabut laptop di HP, jalankan langkah 3, lalu tekan **Tolak** di HP → laptop menampilkan "Pairing ditolak di HP." Setelah itu pairing ulang seperti langkah 4.
7. Kirim hasil ke Claude (waktu pairing, dan langkah yang tidak sesuai).

M5 selesai (keputusan Han, 2026-09-28).


Sisa terbuka dari M5 (tidak menghalangi, dicatat): Termux belum terpasang (DoD 5 app); app POS belum dicek khusus; kebocoran display lama berisi task Pengaturan (HANDOFF); notifikasi Android di desktop = Phase 2 (Han belum memutuskan dimajukan).

Terakhir diperbarui: 2026-10-01

## Arsip M5 (selesai, 2026-09-28)

### Checklist M5
- [x] Launcher §5.8: wallpaper (`DesktopActivity`), taskbar overlay (Start, ikon jendela, Wi-Fi, baterai, jam), Start menu (grid app + cari, Enter = buka app teratas, Esc = tutup), tombol Win = Start menu. ADR-008.
- [x] `listTasks/focusTask/minimizeTask/closeTask/resizeTask` (AIDL 10–14) + taskbar polling 700 ms. Klik ikon = fokus / minimize, klik kanan = tutup.
- [x] Cascade posisi jendela baru.
- [~] Non-resizable / orientasi terkunci: diluncurkan freeform, ukuran dari sistem bila resize ditolak. Perlu dicek Han dengan app POS.
- [ ] DoD: Chrome, WhatsApp, Google Docs, app POS (`hcs.hitachi.pos`), Termux (**belum terpasang di HP**): buka, geser, resize, minimize, tutup dari taskbar.

Diuji Claude di Fold5: desktop + taskbar tampil, Start menu + cari "calc" → Enter membuka Kalkulator sebagai jendela; dua jendela + ikon taskbar; minimize/fokus/resize lewat API OK. Uji klik taskbar lewat mouse terhenti karena Han sedang memakai laptop.

## Masukan Han (M5, 2026-09-27)
- Split bawaan Samsung memindahkan app ke layar HP → dibuat snap sendiri: Win+←/→ (setengah layar), Win+↑ (maksimal), Win+↓ (kembalikan/minimize), dan menu klik kanan ikon taskbar (kiri/kanan/maksimal/minimize/tutup). Split Samsung tetap bisa terpencet dari handle jendela; hindari.
- Tampilan dibuat ulang: ikon di tengah, Start berlogo 4 kotak, panel kaca (blur bila didukung), indikator app aktif, ikon Wi-Fi/baterai, jam + tanggal, Start menu di tengah.
- Penataan multi-jendela sendiri (bukan split Samsung): tombol **Susun semua jendela** di taskbar (2 = kiri/kanan, 3 = tiga kolom, 4 = empat kotak, lebih = grid), menu klik kanan (kiri, kanan, 4 pojok, sepertiga, maksimal), Win+←/→ lalu Win+↑/↓ = pojok. Semua memberi jarak 4 px dari tepi agar One UI tidak memindahkan app ke HP. Diuji: 3 jendela → 3 kolom, tetap di desktop.
- 5 jendela atau lebih: **mode geser** (3 kolom tampil, sisanya disembunyikan). Geser dengan tombol ‹ › di taskbar, roda mouse di atas taskbar, atau Win+Ctrl+←/→; klik ikon jendela yang tersembunyi = digeser ke sana. Diuji: 6 jendela, geser +2 OK.
- Taskbar dijaga selalu terlihat: jendela yang menjadi fullscreen diubah otomatis menjadi jendela maksimal di atas taskbar (WCT setWindowingMode, AIDL 16, versionCode 15); jendela yang dibiarkan menutupi taskbar digeser naik. Diuji: app dibuka fullscreen → jadi 4,4–1916,1024.
- **Taskbar pindah ke dalam lapisan desktop (DesktopActivity), bukan overlay** — Pengaturan Samsung (dan app sejenis, mis. bank) menyembunyikan semua overlay app lain (`SYSTEM_FLAG_HIDE_NON_SYSTEM_OVERLAY_WINDOWS`), itu penyebab Han 'stuck' tanpa taskbar. Menu (Start, panel, klik kanan) tetap overlay; bila app penyembunyi tampil, app itu diminimize selama menu terbuka (AIDL `overlayBlockers` = 17, versionCode 16). Diuji: Pengaturan terbuka → taskbar tetap tampil.
- Geser barisan: Shift+roda / roda samping / usap dua jari ke samping di mana saja, roda di atas wallpaper atau taskbar. Diuji: 6 jendela, '1–3 / 6' → '2–4 / 6'. (Bug: status mode geser tidak terbaca thread input — diperbaiki dengan `@Volatile`.)
- Client laptop: mode jendela (default) atau layar penuh (`m4-restart.ps1 -Fullscreen`, Ctrl kanan+F). Tombol Maximize (□) / klik dua kali judul jendela = layar penuh. Saat layar penuh, mouse di tepi atas → bar **Mode jendela / Minimize / Tutup**. Diuji: bar muncul.
- App **layar penuh tanpa header** (Win+F atau menu klik kanan). Mode fullscreen Android selalu menutupi taskbar (batas ukuran diabaikan, diuji), jadi saat itu muncul pill di bawah: Start / Keluar layar penuh / Minimize. Diuji: masuk & keluar layar penuh OK (AIDL `setTaskWindowing` = 18, versionCode 17).
- Judul jendela LELANA kini memuat petunjuk layar penuh (□ atau Ctrl kanan+F) dan status keyboard; saat masuk layar penuh muncul petunjuk 5 detik cara kembali. Statistik (fps dll.) disembunyikan secara bawaan (F1 / Ctrl kanan+I).
- Frame rate: laptop Han 59 Hz, jadi 60 fps (sudah dipakai saat ada gerakan, M3: 59,8 fps) adalah batas yang terlihat. Angka rendah di statistik saat layar diam itu normal (frame hanya dikirim bila ada perubahan).
- Notifikasi app Android di desktop LELANA: PLAN menaruhnya di Phase 2. Menunggu keputusan Han apakah dimajukan.
- **Frame rate: default tertinggi sesuai perangkat** (refresh monitor laptop, dibatasi layar HP & encoder), bisa diatur `--fps N` / `m4-restart.ps1 -Fps N`. Diukur: 60 → 60,0 fps; 120 → 117,8 fps (`docs/measurements/m5.md`).
- Suara belum pindah ke laptop: itu **M8 (Audio)**, belum dikerjakan.

## Verifikasi Manual untuk Han (M5)
Build terpasang (versionCode 14). Dari `D:\lelana`:
`.\tools\scripts\m4-restart.ps1`
1. Jendela LELANA menampilkan desktop dengan taskbar di bawah (tombol **L** = Start).
2. Klik **L** (atau tekan tombol Windows), ketik nama app, Enter / klik ikon. Buka: Chrome, WhatsApp, Google Docs, Hitachi POS.
3. Geser jendela lewat garis kecil di atas jendela; ubah ukuran dari sudut jendela.
4. Klik ikon app di taskbar: jendela teratas → minimize; klik lagi → muncul. Klik kanan ikon → app ditutup.
5. Catat app yang tidak bisa di-resize / tampil aneh, dan pasang Termux bila ingin diuji (DoD).
6. Kirim hasil ke Claude.

## Keputusan yang sudah diambil
- ADR-002: semua kode sendiri; Windows client C++ native.
- ADR-003: FGS `connectedDevice`, versi toolchain dipin (bagian Shizuku digantikan ADR-004/006).
- ADR-004 (disetujui Han 2026-09-27): Shizuku diganti "Lelana Starter" milik sendiri.
- ADR-005: jalur layar virtual + encoder.
- ADR-006: rancangan Lelana Starter (pairing lewat notifikasi, watcher rebind, versi daemon, WRITE_SECURE_SETTINGS).
- Layar HP selama sesi: menyala redup/hitam (ADR-005 opsi a). **Diubah Han 2026-09-27 (M4): HP dibuka sekali di awal sesi dan tidak mengunci selama sesi** (clipboard butuh HP tidak terkunci).
- applicationId: `com.laksa.lelana`. Port: 47800 control / 47801 video / 47802 audio.

## Arsip M4 (selesai, 2026-09-27)

### Checklist M4
- [x] Mouse: move/hover, klik kiri/kanan/tengah, drag, scroll (termasuk scroll halus pecahan). Tombol samping = Back/Forward.
- [x] Keyboard: inject key event dipilih, UHID ditunda (ADR-007). Shortcut Ctrl/Alt/Win, modifier sebagai key event.
- [x] Input teks non-ASCII lewat clipboard + Ctrl+V: `abc é ñ 你好 😀` masuk utuh (HP tidak terkunci). Ctrl+A/C/V juga jalan (teks tergandakan).
- [x] Keyboard grab di client (hook, hanya saat jendela di depan) + host key **Ctrl kanan** (tap = grab on/off; +F layar penuh; +I statistik).
- [x] IME policy: `setDisplayImePolicy(HIDE)` saat layar virtual dibuat.
- [ ] DoD: ketik dokumen di Google Docs + chat WhatsApp; Ctrl+C/V/Z/A berfungsi. Ctrl+A/C/V & non-ASCII lolos di `InputTestActivity`; Docs/WhatsApp menunggu Han.

Hasil ukur: `docs/measurements/m4.md` (600 gerakan mouse 100% sampai, jeda inject→app 8–11 ms; key 3–8 ms).

## Keputusan Han (M4, 2026-09-27): HP tidak terkunci selama sesi, hanya redup
Alasan: Android tidak memberi clipboard ke app mana pun saat HP terkunci (Ctrl+C/V & huruf non-ASCII gagal). Menggantikan bagian "HP tetap terkunci" dari opsi (a) ADR-005.
- [x] `SessionScreenActivity`: kalau HP terkunci saat sesi mulai, layar PIN HP muncul sekali (`requestDismissKeyguard`). Setelah PIN dimasukkan, layar tetap menyala redup-hitam (`FLAG_KEEP_SCREEN_ON`) jadi tidak mengunci lagi karena timeout. Diuji: layar PIN muncul (`Bouncer`); Han memasukkan PIN → `deviceLocked=0`, masih terbuka > 1 menit kemudian.
- Batas: kunci aman (PIN) tidak bisa dibuka tanpa Han. Menekan tombol power tetap mengunci HP; layar LELANA dan permintaan PIN muncul lagi.

## Hasil verifikasi Han (M4, 2026-09-27)
- Docs & WhatsApp: jalan. **Enter di WhatsApp tidak mengirim pesan** — perilaku bawaan WhatsApp untuk keyboard fisik (Enter = baris baru). Solusi: WhatsApp → Setelan → Chat → aktifkan "Enter untuk kirim". Menunggu konfirmasi Han.
- Permintaan Han (dicatat untuk nanti, bukan M4): saat memakai **smart TV / layar tambahan**, keyboard & mouse fisik (disambung ke HP, mis. Bluetooth) harus berfungsi. PLAN §8 menaruh dukungan TV di Phase 4; multi-monitor di Phase 3. Konsekuensi untuk desain: input fisik yang tersambung ke HP dikirim Android ke layar yang sedang fokus, bukan lewat Lelana Link — perlu dirancang saat fitur itu dikerjakan (ADR-007).

## Verifikasi Manual untuk Han (M4)
Build terbaru sudah terpasang di Fold5 (versionCode 12). Client: `windows-client\build\RelWithDebInfo\lelana-client.exe`. HP tersambung USB.

1. Jalankan (PowerShell, dari `D:\lelana`), buka Google Docs di layar virtual:
   `.\tools\scripts\m4-restart.ps1 -Launch com.google.android.apps.docs.editors.docs/com.google.android.apps.docs.app.NewMainProxyActivity`
   (kalau Docs tidak terbuka, jalankan tanpa `-Launch`, lalu cari app lewat HP; M5 akan menambah launcher).
2. Di jendela LELANA: gerakkan mouse (pointer Windows = pointer Android), klik, klik kanan, scroll roda/touchpad, drag untuk memilih teks. Buat dokumen dan ketik beberapa kalimat. Coba Ctrl+A, Ctrl+Z, Shift+panah, Enter, Backspace, Delete, Home/End.
3. Tekan **Ctrl kanan** sekali: judul jendela berubah "keyboard bebas" (Alt+Tab kembali ke Windows). Tekan lagi: "keyboard ditangkap" (Alt+Tab & tombol Windows dikirim ke Android). Ctrl kanan + F = layar penuh.
4. **Uji HP tidak terkunci:** saat sesi mulai, HP menampilkan layar PIN. Masukkan PIN; layar HP harus jadi hitam redup dan tetap menyala (tunggu > waktu layar mati HP, mis. 1–2 menit, HP tidak boleh mengunci). Di Docs: pilih teks, Ctrl+C, lalu Ctrl+V; ketik `é` atau `ñ` dari keyboard laptop. Catat hasilnya.
5. (Opsional) WhatsApp: `.\tools\scripts\m4-restart.ps1 -Launch com.whatsapp/.Main`, ketik pesan ke diri sendiri, Enter.
6. Kirim ke Claude: apa yang tidak jalan / terasa lambat, dan hasil langkah 4.

## Arsip M3.5 (selesai, 2026-09-27)
- [x] Pairing Wireless debugging dari dalam app (kode 6 digit diketik lewat notifikasi; SPAKE2 sendiri). Berhasil di Fold5.
- [x] Klien ADB-over-TLS ke HP sendiri (mDNS, kunci RSA app, sertifikat X.509 sendiri). Berhasil.
- [x] `app_process` sebagai shell + serah-terima Binder + daemon + rebind + penggantian daemon versi lama. Berhasil (uid 2000, 0 hidden API gagal; rekaman 10 detik lewat daemon baru valid).
- [x] Start otomatis: app menyalakan Wireless debugging sendiri (`WRITE_SECURE_SETTINGS`), diuji dengan mematikannya lewat adb → app menyalakan lagi + daemon hidup ±3 detik. **Uji reboot OK (2026-09-27):** tanpa membuka app, `BootReceiver` menyalakan HostService (FGS) → daemon hidup ±4 detik setelah BOOT_COMPLETED, uid 2000, terhubung. Versi pertama (connect langsung dari receiver) gagal: proses app dibekukan sebelum selesai.
- [x] Shizuku dihapus dari Gradle, manifest, kode, `NOTICE`.
- [x] Verifikasi Han: tampilan "sudah dipasangkan" OK; reboot → aktif sendiri. **Selesai.**

## Verifikasi Manual untuk Han (M3.5)
1. Pasang build terbaru (sudah terpasang di Fold5, versionCode 11). Tanpa Shizuku, buka LELANA: kartu "Lelana Starter" harus bilang sudah dipasangkan, dan "Proses privileged" harus "Terhubung — uid 2000".
2. Swipe LELANA dari recents, buka lagi: harus terhubung lagi dalam beberapa detik tanpa tindakan apa pun.
3. **Uji reboot:** restart HP, buka kunci, tunggu ±30 detik dan pastikan Wi-Fi tersambung, lalu buka LELANA. Catat: apakah "Terhubung" sendiri, atau butuh menekan "Nyalakan proses", atau gagal (dan pesannya). Ini menentukan apakah start otomatis berjalan di Fold5.
4. (Opsional) Copot Shizuku dari HP: LELANA harus tetap jalan.
5. Kirim hasil ke Claude; kalau baik, M3.5 ditandai selesai.

## Blocker / permintaan ke Han
- M4: hasil Verifikasi Manual M4.
- Laptop Han: *Preferred Band* = 5 GHz, *Roaming Aggressiveness* = Lowest, SSID "WiFi-Uji". Jangan pakai SSID "WiFi-Lain" untuk uji.

## Arsip M3 (GO, 2026-09-27)
- [x] `protocol/PROTOCOL.md` draft v0 (control + video framing, PING/PONG, probe, cache GOP).
- [x] Android `link/`: `LinkServer` (hanya debug + `--insecure-dev`), `LinkSession`, `VideoStream` (cache GOP, antrean kirim terbatas, buang sampai keyframe saat lambat), `ProbeBus`; `DisplaySession` dipakai bersama M2. Kartu "Lelana Link (uji)" di app. versionCode 5 / 0.3.0-m3.
- [x] Windows client C++20 (`windows-client/`, `build.ps1`): Winsock, Media Foundation H.264 (DXVA/D3D11, low latency), render D3D11 VideoProcessor, overlay D2D/DirectWrite (F1), layar penuh (F11), sinkronisasi jam PING/PONG, `--probe`, `--duration`, `--stats-csv`, watchdog thread video.
- [x] Latency probe otomatis (klik → frame ter-decode). **USB (adb forward): p50 48 ms, p95 60 ms, p99 70 ms, 100/100, 60 fps stabil.**
- [x] **Uji lewat Wi-Fi 5 GHz: p50 47,6 / p95 62,0 / p99 64,8 ms, 100/100** (setelah Han mengunci laptop ke 5 GHz + SSID "WiFi-Uji").
- [x] Uji 15 menit Wi-Fi: 59,8 fps rata-rata, 888/890 detik ≥ 55 fps, tidak putus, drop 0.
- [x] Mode layar HP redup (`SessionScreenActivity` + `PhoneScreenKeeper`): tombol power → layar menyala lagi 0,17–0,77 s; aktif selama uji 15 menit.
- [x] Client: saat koneksi putus, pesan jelas + keluar dengan rapi (reconnect otomatis ditunda ke M6/M9, dicatat di m3.md).
- [x] `docs/measurements/m3.md` + rekomendasi: **GO**.
- [x] **Keputusan Han: GO** (2026-09-27).

## Blocker / permintaan ke Han
- Tidak ada. Mulai M3.5 di sesi baru.
- Laptop Han: *Preferred Band* = 5 GHz, *Roaming Aggressiveness* = Lowest (diubah Han 2026-09-27), tersambung ke SSID "WiFi-Uji". Jangan pakai SSID "WiFi-Lain" untuk uji (terpisah dari HP).

## Arsip M2 (ditutup untuk Fold5, 2026-09-27)
- [x] AIDL `createDisplay`/`destroyDisplay`/`launchApp`; `DisplayController`, `TaskController`, `DisplayWakeLock`; `VideoEncoder`, `StreamRecorder`, `DebugCapture`, `TestPatternActivity`.
- [x] Fold5: video valid (pola uji, Pengaturan freeform, Chrome); ADR-005; `docs/measurements/m2.md`.
- [x] Verifikasi Han: 4 rekaman lewat tombol app valid; MP4 terputar di laptop, bar bergerak (dikonfirmasi Han).
- [ ] HP uji ke-2 (menyusul, disetujui Han; sebelum M9)

## Arsip M1 (selesai di Fold5, 2026-09-27)
- [x] Project Gradle `app`/`privileged`/`aidl`; onboarding Shizuku; daemon + ping + probe + rebind; HostService FGS + Wi-Fi lock; layar status.
- [ ] HP uji ke-2 dan ke-3 (menyusul, sebelum M9)

## Instalasi iQOO (2026-11-01)
- APK debug tersedia `0.6.0-m6` (versionCode 18, artefak 2026-10-01) dipasang melalui ADB ke vivo/iQOO I2401, Android 16, serial `SERIAL_HP`: `adb install -r` = `Success`.
- `com.laksa.lelana/.ui.MainActivity` dibuka: `am start -W` = `Status: ok`, cold start 531 ms; proses aplikasi terdeteksi (PID 6706).
- Percobaan build baru dihentikan karena belum menghasilkan keluaran lanjutan; instalasi memakai APK yang sudah tersedia. Koneksi privileged dan sesi desktop belum diverifikasi. M6 tetap terbuka.

### Verifikasi Manual iQOO (Han)
Pastikan layar LELANA tampil di iQOO. Periksa status Lelana Starter, Proses privileged, dan Lelana Link; laporkan status atau pesan error yang terlihat. Bila diminta pairing Wireless debugging, selesaikan alur Lelana Starter di HP. Jangan tandai M6 selesai sebelum hasil verifikasi Han.

## Client Windows iQOO melalui ADB USB (2026-11-01)
- Wi-Fi `192.168.x.x:47800` timeout (WSA 10060). Sesuai permintaan Han, gunakan ADB forward USB port 47800/47801 ke serial `SERIAL_HP`; protokol Lelana tetap TLS.
- Pairing ulang diperlukan karena pin untuk `127.0.0.1` berasal dari HP lain. Pairing iQOO berhasil dan dipercaya.
- Awalnya host menolak dengan `privileged process not connected`. Daemon Lelana version 18 dinyalakan langsung sebagai shell melalui `app_process` ADB, tanpa mengubah kode.
- Client tersambung: session 1636742980, 1920x1080 @ 160 dpi, H.264, 60 fps yang dinegosiasikan. Log: `logs/iqoo/client-usb-active.log`. Angka fps ini bukan hasil pengukuran throughput.
- Verifikasi Manual Han: buka kunci iQOO bila diminta; pastikan desktop/taskbar muncul di Windows, buka aplikasi dari Start dan coba mouse/keyboard. Laporkan tampilan atau input yang gagal. M6 tetap menunggu verifikasi.

## Desktop iQOO / izin overlay (2026-11-01)
- Client melalui ADB USB berhasil membuka sesi desktop, tetapi Start menyebabkan crash `WindowManager.BadTokenException: permission denied for window type 2038` di `DesktopShell.showStartMenu`.
- Han secara eksplisit menyetujui izin Tampil di atas aplikasi lain untuk Lelana. `appops set` melalui shell tidak mempertahankan mode allow pada iQOO; pembacaan balik tetap `default`.
- Halaman Android `MANAGE_OVERLAY_PERMISSION` untuk `com.laksa.lelana` dibuka agar Han mengaktifkan izin melalui UI OEM. Belum ada perubahan kode.
- Verifikasi Manual Han: aktifkan izin overlay untuk Lelana di HP, lalu jalankan ulang client USB dan pastikan wallpaper/taskbar serta menu Start tampil tanpa crash. M6 belum selesai.

## Panduan pengguna dan pemulihan iQOO (2026-11-01)
- Han mengaktifkan izin overlay dari Pengaturan; pembacaan ADB mengonfirmasi `SYSTEM_ALERT_WINDOW: allow`.
- Aplikasi dan client dimulai ulang setelah crash sebelumnya. Client USB/TLS terhubung kembali: session 1275285876, 1920x1080 @ 160 dpi, H.264, permintaan 60 fps.
- Panduan pengguna ditambahkan di `docs/panduan-pengguna.md`: izin overlay beserta variasi nama menu, posisi Start, pairing, koneksi Wi-Fi, jalur pengujian ADB USB, dan pemecahan masalah. Ini dokumentasi pengguna; belum menambahkan panduan di UI aplikasi.
- Verifikasi Manual Han: pastikan desktop/taskbar terlihat, klik Start dan buka satu aplikasi. Laporkan jika sesi masih tertutup setelah izin aktif. M6 tetap terbuka.

- Ulang jalankan iQOO (2026-11-01, permintaan Han): ADB USB serial SERIAL_HP aktif, izin overlay allow, client tersambung session 2091102330 pada 1920x1080 @ 160 dpi (H.264, permintaan 60 fps). Verifikasi Manual Han: pastikan desktop terlihat, buka Start dan satu aplikasi; M6 tetap menunggu hasil.

- Mulai ulang karena navigasi macet (Han, 2026-11-01): sesi sebelumnya hanya menerima 105 frame/186,5 detik, dengan jeda video hingga 95 detik sementara RTT control tetap sekitar 1–2 ms; ini gejala, belum bukti penyebab input. Host dimulai ulang, ADB forward dibuat ulang, client membuka sesi 2021700580 (1920x1080 @160 dpi). Keyguard showing=false/inputRestricted=false, HP awake. Verifikasi Manual Han: klik Start dan satu aplikasi pada sesi baru, coba Kembali/Desktop; laporkan apakah pointer bergerak dan tombol merespons. Belum ada perubahan kode; M6 tetap terbuka.

## Koneksi USB untuk dipakai Han — 2026-11-03 13:25 WIB
- Han meminta baseline koneksi diperiksa, lalu meminta langsung menjalankan melalui ADB. Laptop LAPTOP-UJI, IPv4 192.168.x.x, gateway192.168.x.x, internet TCP443 berhasil. iQOO USBSERIAL_HP tersedia, tetapi `cmd wifi status` menyebut tidak tersambung; Settings menampilkan LAPTOP-UJI password incorrect. IP192.168.x.x/port44847 adalah endpoint lama, jangan dipakai sebagai bukti kondisi sekarang. Tidak mengubah sandi, adaptor/band, firewall atau router.
- Forward USB lokal47800/47801/47802 dibuat dan dipertahankan. Jendela GUI yang sudah terbuka PID10764 kemudian terhubung: judul `LELANA — I2401 · Keyboard ke HP · Audio laptop aktif`; UI HP `Laptop terhubung` / `Workspace terhubung`. Sesi dibiarkan terbuka untuk Han. Percobaan client kedua PID16144 gagal TLS dan keluar; log usb-client-20261103-132414 bukan sesi yang berhasil. Buka Android activity yang benar: com.laksa.lelana/.ui.MainActivity.
- Ini bukti koneksi USB nyata, bukan penerimaan wireless atau uji nada baru. Notifikasi live belum terbaca/terverifikasi; M9 tetap terbuka. Jangan menjalankan CTest yang memakai47800/47801 selama forward/sesi Han aktif.

## Menu "Server internet" di AirDesk desktop (2026-12-26)

Paket `rust\package.ps1` kini membawa relay. Di aplikasi terpasang: Pengaturan > "Server internet…" membuka jendela (sebagai Administrator) untuk memasang server, menambah dan mencabut pengguna, dan melepas server.

- [x] `package.ps1` lulus (tes workspace dan isi paket); pemasang unsigned di `rust\out\0.10.0`.
- [x] Jendela diuji dengan -Uji (tanpa mengubah Windows): siapkan berkas, tambah pengguna. Tombol tampil di Pengaturan.
- [ ] Belum dicoba: pemasangan sungguhan dengan Administrator (izin folder, firewall, tugas otomatis, restart), Cabut, Lepas server, dialog simpan undangan.

### Verifikasi Manual (di PC server)
1. Jalankan `airdesk-setup-0.10.0-x64.exe`, buka AirDesk, Pengaturan, "Server internet…", setujui permintaan Administrator.
2. Isi alamat publik PC, tekan "Pasang / perbarui server"; teruskan port 47900 di router.
3. Isi nama, "Tambah pengguna", simpan berkas `.airdesk`, buka di laptop pengguna lewat "Buka undangan internet…".
4. Restart PC, pastikan server menyala sendiri, lalu sambungkan HP dari jaringan lain.
