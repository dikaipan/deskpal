# Panduan Eksperimen M0 (untuk Han)

Tujuan: membuktikan bahwa aplikasi Android bisa berjalan sebagai **jendela freeform di layar virtual 1920×1080** dan ditampilkan **wireless** di laptop, memakai scrcpy asli (v4.1) sebelum kita menulis kode sendiri.

> ADB dari laptop hanya dipakai di eksperimen ini. Produk tidak boleh memakainya (PLAN §2.5).

Target: 3 HP — Pixel (stock), Samsung (One UI), Xiaomi/Oppo. Usahakan **minimal satu HP Android 11 atau 12** dan **satu Android 14+** (lihat alasan di bagian 5).

Waktu: ± 45–60 menit per HP.

---

## 0. Persiapan laptop (sekali saja)

1. Laptop dan HP di **Wi-Fi yang sama**, idealnya **5 GHz**. Catat band dan merek router.
2. Siapkan scrcpy:
   - **Build dari source (tugas M0):**
     ```powershell
     .\tools\scripts\build-client.ps1 -InstallDeps
     ```
     Pertama kali akan meminta password sudo WSL dan butuh 15–40 menit (compile FFmpeg/SDL). Hasil: `windows-client\dist\win64\scrcpy.exe`.
   - **Jika build belum berhasil**, eksperimen boleh jalan paralel pakai rilis resmi `scrcpy-win64-v4.1.zip` dari https://github.com/Genymobile/scrcpy/releases/tag/v4.1 (SHA-256 `5b12172b3264b2889f4583ee64752ce832e29bc8b1089dca81093459697165db`). Ekstrak, lalu tambahkan `-Scrcpy C:\path\scrcpy.exe` ke setiap perintah di bawah. Catat di hasil bahwa yang dipakai build resmi.
3. Cek versi: `.\windows-client\dist\win64\scrcpy.exe --version` → harus `scrcpy 4.1`.

## 1. Sambungkan HP lewat Wireless Debugging

Di HP:
1. Aktifkan **Developer options** (ketuk *Build number* 7×).
2. Developer options → **Wireless debugging** → ON.
3. Ketuk **Pair device with pairing code**. Muncul `IP:PORT_PAIR` dan kode 6 digit.

Di laptop (pakai `adb.exe` yang ada di folder scrcpy agar versi cocok):
```powershell
$adb = ".\windows-client\dist\win64\adb.exe"
& $adb pair 192.168.x.x:PORT_PAIR      # masukkan kode 6 digit
& $adb connect 192.168.x.x:PORT_CONNECT # port di layar utama Wireless debugging (beda dengan port pairing)
& $adb devices
```
Jika lebih dari satu HP terhubung, tambahkan `-Serial 192.168.x.x:PORT_CONNECT` ke semua perintah script di bawah.

Catatan merek:
- **Xiaomi/HyperOS:** aktifkan juga *USB debugging (Security settings)* — tanpa ini input dari laptop ditolak.
- **Oppo/ColorOS:** matikan *Permission monitoring* / *Disable permission monitoring* di Developer options bila input tidak jalan.

## 2. Catat info perangkat
```powershell
.\tools\scripts\m0-experiment.ps1 -Action info
```
Salin output ke `docs/measurements/m0.md` bagian HP yang sesuai.

## 3. Aktifkan freeform
```powershell
.\tools\scripts\m0-experiment.ps1 -Action freeform
```
Script menyimpan nilai lama ke `logs\m0\` lalu set `enable_freeform_support`, `force_resizable_activities`, `force_desktop_mode_on_external_displays` = 1.
Setelah selesai semua eksperimen di HP ini, kembalikan dengan `-Action restore`.

Jika pada langkah 4 aplikasi **tidak** tampil sebagai jendela (tidak ada title bar/tidak bisa digeser), **reboot HP**, sambungkan ulang (langkah 1), lalu ulangi langkah 4. Catat apakah reboot diperlukan.

## 4. Eksperimen

Setiap `run` membuka jendela scrcpy dan menulis log (termasuk FPS) ke `logs\m0\`. Tutup jendela scrcpy untuk mengakhiri.

Default layar virtual: `1920x1080/160` (DPI ala desktop). Untuk membandingkan ukuran UI, tambahkan `-Size 1920x1080/240`.
Angka FPS di log naik-turun itu normal: scrcpy hanya mengirim frame saat layar berubah (diam = FPS rendah). FPS yang relevan adalah saat scroll/video.

### E1 — Layar virtual + aplikasi (dengan dekorasi sistem)
```powershell
.\tools\scripts\m0-experiment.ps1 -Action run -App com.android.chrome
```
Amati:
- Apakah muncul launcher/taskbar bawaan HP di layar virtual? (Samsung/Pixel Android 14+ kadang punya.)
- Apakah Chrome tampil **fullscreen** atau **jendela freeform** (ada title bar, bisa digeser/resize dengan mouse)?
- Ketik di omnibox Chrome dengan keyboard laptop. Apakah keyboard virtual muncul di **layar HP**? (Harusnya tidak, karena `--display-ime-policy=local`.)

### E2 — Tanpa dekorasi sistem
```powershell
.\tools\scripts\m0-experiment.ps1 -Action run -App com.android.chrome -ExtraArgs "--no-vd-system-decorations"
```
Bandingkan dengan E1. (Ini kondisi yang akan kita pakai nanti, karena launcher buatan kita sendiri.)

### E3 — Beberapa aplikasi di satu layar virtual
Jalankan E1 lagi. Setelah Chrome terbuka, dari **jendela scrcpy** buka aplikasi lain (lewat launcher bawaan jika ada). Jika tidak ada launcher, ulangi dengan `-App` launcher pihak ketiga, misalnya Fossify Launcher (`org.fossify.home`, dari F-Droid) atau Taskbar (`com.farmerbb.taskbar`, Play Store):
```powershell
.\tools\scripts\m0-experiment.ps1 -Action run -App org.fossify.home -ExtraArgs "--no-vd-system-decorations"
```
Amati: apakah 2–3 aplikasi bisa tampil sebagai jendela bersamaan? Bisa digeser/resize/tutup?

### E4 — Latency subjektif
Di E1, gerakkan kursor & scroll halaman web panjang. Nilai 1–5:
1 = tidak bisa dipakai, 3 = terasa lag tapi usable, 5 = terasa seperti lokal.
Catat juga rata-rata angka `fps` dari log saat scroll.

### E5 — Stabilitas 15 menit
Jalankan E1 dengan video YouTube diputar di Chrome (resolusi apa saja) selama **15 menit**. Catat: putus? freeze? HP panas (sentuh: dingin/hangat/panas)? baterai awal → akhir (%).

### E6 — HP dikunci (risiko terbesar)
Jalankan E1 dengan video YouTube diputar, lalu:
1. Tekan tombol power HP (layar HP mati). Tunggu 60 detik. Apakah video di laptop **tetap bergerak**? Apakah mouse/keyboard dari laptop masih berfungsi?
2. Nyalakan layar HP tapi **jangan buka kunci**. Sama: tetap jalan?
3. Tunggu 5 menit dalam kondisi terkunci. Masih jalan?
4. Ulangi langkah 1 dengan `-ExtraArgs "--keep-active"`. Ada perbedaan?

Catat hasil tiap langkah persis. Jika berhenti, catat setelah berapa detik dan apakah kembali saat HP dibuka.

## 5. Kenapa versi Android penting
Di scrcpy v4.1, flag `ALWAYS_UNLOCKED` / `TRUSTED` / `OWN_DISPLAY_GROUP` pada layar virtual hanya dipasang untuk **Android 13+**, dan `OWN_FOCUS` untuk **Android 14+** (`windows-client/server/.../NewDisplayCapture.java`). Jadi hasil E6 di Android 11/12 kemungkinan berbeda dari Android 13+. Hasil ini menentukan apakah Android 11–12 realistis didukung.

## 6. Setelah selesai
1. `.\tools\scripts\m0-experiment.ps1 -Action restore`
2. Isi tabel di `docs/measurements/m0.md` (satu blok per HP) — atau kirim saja catatan mentah + folder `logs\m0\` ke Claude untuk dirapikan.
3. Matikan Wireless debugging di HP.
