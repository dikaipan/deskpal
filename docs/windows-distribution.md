# Distribusi Windows — kandidat M9

Kandidat uji lokal Windows x64, **unsigned**, belum rilis publik. M9 dan verifikasi iQOO tetap terbuka. Tidak memerlukan Android SDK/ADB di laptop pengguna. TLS 1.3 Schannel membutuhkan Windows 11; Windows 10 belum dinyatakan didukung.

## Membuat paket (developer)
Dari PowerShell di `D:\deskpal`:

```powershell
.\windows-client\package.ps1
```

MSVC Build Tools, Windows SDK, CMake, dan Ninja diperlukan hanya di mesin build. Script menghasilkan `windows-client/out/0.9.0-m9/deskpal-setup-0.9.0-m9-x64.exe`, NOTICE.txt, dan SHA256SUMS.txt. Tidak memasukkan APK debug ke paket Windows. Tidak memilih signing key atau mengunggah paket. Code signing harus diputuskan Han sebelum rilis publik.

## Verifikasi Manual Windows (Han)
1. Tutup client lama. Klik dua kali installer kandidat, setujui pemasangan per pengguna. Tidak boleh meminta admin. File berada di `%LOCALAPPDATA%\Programs\Deskpal`.
2. Cari **Deskpal** di Start Menu lalu buka. Hub GUI tampil tanpa terminal: pilih HP yang ditemukan/tersimpan, atau isi alamat manual dari HP, lalu Buka workspace. Perangkat tersimpan belum tentu online. Pastikan HP dan laptop memakai jaringan yang saling terhubung; cocokkan kode pairing bila diminta. Judul iQOO harus memakai identitas iQOO/I2401. Sesudah desktop ditutup, layar awal muncul kembali.
3. Tutup client, jalankan installer lagi, lalu buka shortcut: pemasangan ulang harus berhasil dan data pairing tetap ada. Coba memasang ketika client masih terbuka: bila Windows mengunci file, tutup client lalu ulangi setup; tidak boleh mematikan client secara paksa.
4. Windows Settings → Apps → Installed apps → Deskpal → Uninstall. Konfirmasi hapus. Shortcut dan file aplikasi harus hilang; data pairing tetap di `%LOCALAPPDATA%\Deskpal`. File tambahan milik pengguna di folder aplikasi tidak boleh ikut dihapus.
5. Pasang ulang dan sambungkan lagi. Ulangi pada laptop kedua tanpa MSVC/Android SDK; catat Windows/GPU, hasil codec/audio/TLS, dan error. Runtime statis menghilangkan kebutuhan redistributable, tetapi belum membuktikan kompatibilitas laptop kedua.

## Bukti otomatis dan batas
Ekstraksi uji memakai folder unik di build; tidak mendaftarkan aplikasi/shortcut, tidak membaca clipboard, dan tidak membuka sesi HP. Hash client tertanam harus sama dengan Release; direktori ekstraksi yang sudah terisi harus ditolak. Uji parser uninstall tidak mengeksekusi uninstall. Install/upgrade/uninstall interaktif tetap menunggu Han. Hasil dicatat di `docs/measurements/m9.md` dan matriks M9.

Build GUI developer berada di `windows-client/build/Release-ui/deskpal-client.exe`. Mode argumen pengujian masih tersedia dan dapat redirect log. Discovery berjalan di worker; memilih perangkat tersimpan mengikat identitas sertifikat, bukan alamat saja. Pairing ulang hanya bila diminta eksplisit. Kegagalan koneksi pada alur GUI kembali ke hub; rincian native tetap pada log pengujian.
