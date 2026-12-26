# TV-PLAN: desktop Deskpal di Smart TV lewat Wi-Fi

Status: **usulan, belum disetujui Han.** Belum ada kode. Disusun 2026-12-26.

PLAN.md menaruh dukungan TV di Phase 4. Mengerjakannya sekarang berarti memajukan urutan, dan itu keputusan Han.

## Sasaran

- HP menampilkan desktop Deskpal (bukan cermin layar HP) di TV tanpa kabel, tanpa laptop.
- Keyboard dan mouse yang tersambung ke HP (Bluetooth) mengendalikan desktop itu (permintaan Han 2026-09-27, ADR-007).

## Cakupan TV: semua merek (jawaban Han, 2026-12-26)

Satu jalur tidak menjangkau semua TV. Dukungan per merek di bawah adalah perkiraan sampai diuji; hasil uji dicatat di `docs/compat.md`.

| TV | Jalur | Catatan |
|---|---|---|
| Samsung, LG | A (Smart View / Screen Share) | Tanpa aplikasi di TV |
| Android TV / Google TV dengan Miracast | A | |
| Android TV / Google TV yang hanya Cast | B | A kemungkinan tidak jalan |
| TV tanpa keduanya | Dongle Miracast, atau kabel HDMI bila HP mendukung keluaran video | Kode T1 yang sama; tidak ada kode khusus |

Akibatnya B menjadi tahap lanjutan untuk TV yang tidak terjangkau A, bukan sekadar cadangan. B tetap dikerjakan setelah T1–T3 selesai.

## Dua jalur

| | A. TV sebagai layar nirkabel HP | B. Aplikasi penerima di TV |
|---|---|---|
| Cara | HP tersambung ke TV lewat fitur layar nirkabel bawaan, Deskpal menggambar desktop di layar itu | Aplikasi TV menjadi client Deskpal Link, seperti client Windows |
| TV yang bisa | Yang menerima Miracast dari HP ini | Android TV / Google TV saja |
| Kode baru | Kecil sampai sedang, di `android-host` | Besar: TLS, pairing, discovery, decoder, audio, input |
| Kendali latensi | Di tangan sistem HP dan TV | Di tangan kita |

**Usulan:** A lebih dulu. B menyusul untuk TV yang tidak terjangkau A, atau lebih awal bila A gagal di T0.
Tizen (Samsung) dan webOS (LG) tidak dibuatkan aplikasi: di sana hanya jalur A.

## T0: eksperimen (penentu, tanpa mengubah produk)

Diulang di setiap TV yang bisa Han akses; mulai dari yang paling sering dipakai.

1. Sambungkan iQOO ke TV lewat layar nirkabel bawaan HP.
2. Cek apakah TV muncul sebagai layar tambahan: `adb shell dumpsys display` (cari layar dengan flag presentation). Cast gaya Chromecast kemungkinan tidak membuat layar seperti ini; dibuktikan di sini.
3. APK uji kecil: `Presentation` di layar itu, menampilkan pola bergerak dan jam milidetik.
4. Sambungkan mouse dan keyboard Bluetooth ke HP, catat ke layar mana pointer dan ketikan pergi.
5. Ukur latensi dengan memotret HP dan TV sekaligus, catat di `docs/measurements/tv-t0.md`.

**Lanjut bila:** layar tambahan muncul, gambar stabil 15 menit, dan Han menilai jeda mouse masih bisa dipakai.

## T1: desktop di TV

- Layar virtual yang sudah ada diarahkan ke `SurfaceView` di `Presentation` pada TV, bukan ke encoder. Tidak ada encode dan jaringan milik kita.
- Ukuran dan DPI mengikuti TV (memakai `resizeDisplay`).
- Tombol "Tampilkan di TV" di Beranda HP, hanya aktif bila layar tambahan ada.
- TV terputus: aplikasi dan tata letak dipertahankan, seperti resume sekarang.
- Satu tujuan pada satu waktu: TV atau laptop.

**Selesai bila:** buka tiga aplikasi di TV, putus dan sambung lagi, tata letak sama.

## T2: keyboard dan mouse fisik

Rancangan bergantung pada hasil T0 langkah 4.

- Usulan awal: activity sesi di HP menangkap input (`requestPointerCapture` untuk mouse), lalu meneruskannya lewat `injectMotion` / `injectKey` yang sudah ada ke layar virtual.
- Pointer digambar oleh desktop kita bila Android tidak menampilkannya.
- UHID tidak dipakai kecuali cara di atas gagal.

**Selesai bila:** klik, klik kanan, seret, gulir, ketik, Alt+Tab, dan tombol Win bekerja di TV.

## T3: suara dan pemakaian lama

- Pastikan suara aplikasi keluar di TV.
- Uji 30 menit video dan 30 menit mengetik; catat suhu dan baterai.
- Layar HP tetap menyala redup dan tidak terkunci (ADR-005, ADR-007).

## T4: aplikasi Android TV (jalur B)

Modul Kotlin baru (`android-tv/`) yang memakai `protocol/PROTOCOL.md` apa adanya. Urutan: video, input, pairing dan discovery, audio. Dibuat ADR dan rencana terpisah.

## Risiko

- iQOO atau TV tidak mendukung Miracast: jalur A batal.
- Jeda Miracast terasa saat mouse digerakkan.
- Pointer atau keyboard fisik diarahkan Android ke layar yang salah.
- Aplikasi dengan proteksi layar mungkin tampil hitam.
