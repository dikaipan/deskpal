# ADR-006: Rancangan Lelana Starter (M3.5)

- **Status:** Accepted
- **Tanggal:** 2026-09-27
- **Milestone:** M3.5 (melengkapi ADR-004)

## Context
ADR-004 memutuskan Shizuku diganti mekanisme milik sendiri. Di M3.5 mekanisme itu dibangun dan diuji di Fold5 (Android 16). Beberapa hal tidak bisa ditentukan sebelum dicoba di perangkat.

## Decision
1. **Pairing** (`adb/PairingClient`, `adb/Spake2`): TLS 1.3 ke port pairing, SPAKE2 di grup Ed25519 (BigInteger, ditulis sendiri), password = kode + 64 byte `SSLSockets.exportKeyingMaterial`, lalu PeerInfo (kunci RSA app, 8192 byte) dienkripsi AES-128-GCM dengan kunci dari HKDF-SHA256. Tidak ada library kripto baru; hanya `javax.crypto`, `java.security`, `android.net.ssl`.
2. **Koneksi** (`adb/AdbConnection`, `adb/AdbDiscovery`): port ditemukan lewat mDNS (`_adb-tls-connect._tcp`), alur `CNXN` → `STLS` → TLS 1.3 dengan sertifikat X.509 yang ditulis sendiri (DER) atas kunci RSA app → `shell:`.
3. **Input kode lewat notifikasi** (`starter/PairReceiver`): Android menutup dialog "Pasangkan dengan kode" begitu user pindah ke app lain, jadi kode diketik di notifikasi (RemoteInput) yang bisa ditarik di atas dialog.
4. **Menyalakan proses privileged**: perintah `shell:` menjalankan `app_process` dengan `CLASSPATH` = APK app, kelas `PrivilegedMain`, di bawah `setsid nohup`. Stream ADB ditahan ±2 detik (`sleep 2`) supaya proses tidak ikut mati saat stream ditutup.
5. **Serah-terima Binder**: proses privileged memanggil `BinderProvider` app lewat `IActivityManager.getContentProviderExternal` + `IContentProvider.call` (hidden API, dicatat di `docs/compat.md`). Provider hanya menerima uid 2000/0.
6. **Rebind**: soket abstrak dari app ke proses shell ditolak SELinux (`Permission denied`), jadi daemon memantau proses app (`ActivityManager.getRunningAppProcesses`, tiap 1 detik) dan mengirim Binder lagi setiap pid app berubah. Tidak pernah mengirim ke proses yang tidak ada (pengiriman itu sendiri akan menyalakannya). Soket abstrak tetap dipakai antar proses shell: daemon baru memakainya untuk mengganti daemon lama.
7. **Versi**: `getVersion()` di AIDL (kode 7). App menolak daemon yang `versionCode`-nya beda dan menggantinya (daemon baru mengirim `QUIT` ke yang lama).
8. **Setelah reboot**: `pm grant WRITE_SECURE_SETTINGS` dijalankan dalam perintah start. Dengan izin itu app menyalakan `adb_wifi_enabled` sendiri, dan `BootReceiver` menyalakan proses app setelah boot agar daemon dihidupkan lagi.

## Consequences
- Shizuku sudah dihapus dari Gradle, manifest, kode, dan `NOTICE`. Tidak ada dependensi pihak ketiga baru.
- Pairing hanya sekali per pemasangan app (kunci RSA disimpan di `noBackupFilesDir`). Hapus data app = pairing ulang.
- Butuh Wi-Fi tersambung saat daemon dinyalakan (syarat Wireless debugging). Setelah daemon jalan, tidak butuh lagi kecuali proses mati.
- Kode kripto (SPAKE2 BigInteger) tidak constant-time. Dipakai sekali per pairing, terhadap adbd di HP yang sama, kode sekali pakai. Perlu ditinjau bila dipakai untuk hal lain.
- Belum diuji: reboot, HP non-Samsung, Android 11–15 (bentuk `IContentProvider.call` berbeda), penggantian jaringan Wi-Fi.
