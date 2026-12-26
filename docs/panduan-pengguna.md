# Panduan pengguna Deskpal

## Memasang dan menyambungkan

1. Laptop: jalankan `deskpal-setup-…-x64.exe`. Pemasang belum ditandatangani; bila Windows memberi peringatan, pilih **Info selengkapnya → Tetap jalankan**.
2. HP: pasang aplikasi Deskpal, buka, lalu ikuti **4 langkah** di layar (menu pengembang, aktivasi, izin menu desktop, sambungkan).
3. Laptop dan HP di Wi-Fi yang sama. Buka Deskpal dari Start Menu, pilih HP, tekan **Sambungkan**.
4. Pertama kali: cocokkan kode di kedua layar. Pilih **Sama, percayai laptop ini** di HP agar berikutnya langsung tersambung.

Bila ada masalah, buka tab **Bantuan** di HP. Di laptop, dialog gagal menyebut langkah perbaikannya.

Setelah HP dinyalakan ulang, sambungkan Wi-Fi, buka Deskpal, lalu tekan **Aktifkan lagi**.

## Pengujian melalui kabel USB (ADB)

Jalur ini untuk pengujian pengembangan, membutuhkan ADB di Windows, USB debugging yang sudah diizinkan, dan proses privileged Deskpal yang sudah terhubung. Sambungkan kabel USB dan buka Deskpal di HP. Dari PowerShell di folder proyek, jalankan:

```powershell
adb devices -l
```

Gunakan serial HP yang ditampilkan untuk meneruskan ketiga port berikut:

```powershell
adb -s SERIAL_HP forward tcp:47800 tcp:47800
adb -s SERIAL_HP forward tcp:47801 tcp:47801
adb -s SERIAL_HP forward tcp:47802 tcp:47802
.\windows-client\build\RelWithDebInfo\deskpal-client.exe --host 127.0.0.1
```

Ganti `SERIAL_HP` dengan serial perangkat tujuan. Koneksi tetap memakai TLS. Kabel harus tetap terpasang. Buka kunci HP jika diminta.

Jika client menolak karena sertifikat berbeda setelah berpindah HP, pastikan kedua perintah forward mengarah ke HP yang Anda maksud. Setelah identitas perangkat dipastikan, jalankan pairing ulang:

```powershell
.\windows-client\build\RelWithDebInfo\deskpal-client.exe --host 127.0.0.1 --pair
```

Cocokkan kode dan setujui di Windows serta HP. Jika muncul `privileged process not connected`, kembali ke Deskpal di HP dan selesaikan aktivasi Deskpal Starter sebelum menyambungkan client lagi.

## Pemeriksaan setelah tersambung

### Aplikasi portrait menyamping (build M9, APK22)
Desktop tetap landscape. Aplikasi yang hanya mendukung portrait ditampilkan tegak dengan ruang kosong samping; Deskpal tidak memaksa aplikasi itu memiliki layout tablet. Jika masih menyamping setelah memperbarui host ke versionCode22, tutup sesi dan sambungkan lagi agar display baru memakai kebijakan rotasi. Pada ROM yang tidak mendukung kebijakan per-display, Deskpal memberi error, tanpa mengubah orientasi layar HP. Uji aplikasi nyata di iQOO masih menunggu hasil Han.

### Pemulihan koneksi dan baterai (build 0.9.0-m9)
Koneksi **TLS ke laptop yang dipercaya** dapat dipulihkan ketika Wi-Fi terputus sementara. Windows menampilkan jendela pemulihan dan mencoba alamat HP yang sama. Setelah tersambung lagi, jendela video Windows mungkin dibuat ulang; aplikasi, teks, dan susunan jendela pada desktop Android dipertahankan. Batas penyimpanan sesi5menit. Kedua sisi perlu build M9.

Menutup client yang masih terhubung mengakhiri sesi; gunakan putus jaringan untuk menguji reconnect. Tutup jendela pemulihan jika ingin berhenti mencoba. Setelah pulih, aktifkan clipboard kembali jika diperlukan dan kirim ulang file yang terputus. Jika HP restart atau alamat IP berubah, buka koneksi baru setelah sesi lama berakhir; pemulihan kasus ini belum didukung.

Kartu **Baterai dan suhu** di HP menampilkan instruksi sesuai merek serta tombol pengaturan aplikasi dan optimasi baterai. Ikuti hanya bila sesi dihentikan saat aplikasi di latar belakang. Aplikasi tidak mengubah pengaturan itu secara otomatis. Saat panas, bitrate video diturunkan; kualitas dipulihkan setelah kondisi lebih dingin stabil30detik. Perilaku FPS dan kestabilan di iQOO masih menunggu verifikasi perangkat.

### Audio ke laptop (build 0.8.0-m8)
Kedua sisi perlu build M8. Di HP, sakelar **Kirim suara perangkat** pada kartu **Audio ke laptop** aktif secara bawaan. Client memulai audio saat terhubung; putar media di aplikasi Android, lalu periksa volume speaker Windows. Mikrofon tidak direkam. Sebagian konten dapat menolak capture; speaker HP dapat ikut berhenti selama audio dialihkan, bergantung ROM.

Untuk menghentikan audio tanpa menutup desktop, klik kanan judul jendela Windows dan hapus centang **Audio laptop**. Centang kembali untuk menyalakannya. Jika sakelar HP sebelumnya dimatikan, nyalakan dulu di HP, kemudian matikan/nyalakan menu Audio laptop setelah sekitar satu detik.

Jika audio tidak tersedia, lihat status pada kartu HP dan judul Windows. Video dan input tetap dapat dipakai. Untuk pengujian USB, port47802 juga harus diteruskan. Menutup client menghentikan capture audio.

### Clipboard dan file (build 0.7.0-m7)
Kedua sisi perlu build M7; client baru tetap bisa terhubung ke host lama tetapi fitur ini tidak aktif.

1. Di HP, pada kartu **Clipboard dan file**, nyalakan **Izinkan clipboard dua arah**.
2. Pada client Windows dalam mode jendela, klik kanan judul jendela atau klik ikon di pojok kiri atas, lalu centang **Clipboard dua arah**. Tunggu status aktif pada judul. Clipboard lama tidak dikirim saat pertama mengaktifkan.
3. Salin teks, tunggu sekitar satu detik, lalu paste di perangkat lain. Matikan sakelar HP atau hapus centang di Windows untuk menghentikan sinkronisasi. HP harus terbuka; gambar dan file di clipboard tidak disinkronkan.
4. Untuk mengirim file, seret dari File Explorer ke jendela desktop Deskpal. Progres tampil di judul Windows dan kartu HP. Tunggu **Tersimpan di Download**. Batas 2 GiB per file, 16 file dalam antrean; folder tidak didukung. File bernama sama ditangani oleh penyimpanan Android tanpa menimpa file yang sudah ada.

Tutup sesi untuk membatalkan transfer. Jika koneksi putus setelah file selesai dikirim tetapi sebelum konfirmasi muncul, periksa Download HP sebelum mengirim ulang.

- Desktop menampilkan wallpaper dan taskbar.
- Tombol empat kotak membuka Start tanpa menutup koneksi.
- Aplikasi dapat dibuka dari Start; mouse dan keyboard bekerja.
- **Ctrl kanan + F** berpindah antara mode jendela dan layar penuh.

Jika Start menyebabkan sesi tertutup, periksa kembali izin tampil di atas aplikasi lain. Jika desktop tetap bermasalah setelah izin aktif, laporkan model HP, versi Android, dan pesan yang terlihat.
