# T0: desktop di Smart TV (docs/TV-PLAN.md)

Status: **belum selesai.** Belum ada TV yang disambungkan.

## Keadaan awal (2026-12-26, iQOO I2405, Android 17)

- Fitur sistem `android.software.activities_on_secondary_displays` ada.
- `dumpsys display` memuat `WifiDisplayAdapter` dengan `featureState=2`, `mWifiDisplayOnSetting=false`, belum ada perangkat yang terlihat. Artinya adapter layar Wi-Fi ada; apakah bisa menyambung ke TV belum diuji.
- APK uji `tools/tv-probe` (`com.laksa.tvprobe`) terpasang dan berjalan. Tanpa TV ia melaporkan "Belum ada layar tambahan"; layar virtual `airdesk-desktop` tidak terhitung sebagai layar presentation.

## Tiruan tanpa TV (2026-12-26, Han tidak punya TV)

- `settings put global overlay_display_devices 1920x1080/240` (layar tiruan bawaan Android) tidak berpengaruh di I2405: nilainya tetap `null`.
- Pengganti: `adb shell am start -n com.laksa.tvprobe/.ProbeActivity --ez simulate true`. TV Probe membuat layar presentation privat `tv-tiruan` 1920x1080.
- Hasil: layar terdeteksi (`Layar tambahan: tv-tiruan`) dan `Presentation` tergambar di sana (tangkapan `screencap -d <id dari dumpsys SurfaceFlinger --display-id>`).
- Saat sesi laptop aktif, activity yang dibuka lewat adb tampil di desktop `airdesk-desktop`, bukan di layar HP (layar HP tertutup lapisan redup).
- **Tidak dibuktikan tiruan ini:** Miracast, kecocokan dengan TV, jeda, suara. Input mouse/keyboard fisik juga belum diuji.

## Daya layar virtual (2026-12-26, I2405)

- `airdesk-desktop` satu kelompok daya dengan layar HP (`displayGroupId 0`), walau dibuat dengan `FLAG_OWN_DISPLAY_GROUP`.
- Dibuat saat HP terkunci: SurfaceFlinger `powerMode=Off` dan tetap Off setelah dibuka (teramati sekali). `TvActivity` menunggu kunci dibuka.
- Dibuat sebelum dikunci: ikut Off saat tidur, On lagi setelah dibuka.

## Belum diuji

| TV (merek, model) | Muncul sebagai layar tambahan | Stabil 15 menit | Jeda | Mouse/keyboard masuk ke |
|---|---|---|---|---|
| | | | | |

## Cara menguji

1. TV: buka mode layar nirkabel (Samsung/LG: Screen Share / Screen Mirroring).
2. HP: buka layar nirkabel bawaan (Smart Mirroring / Cast), sambungkan ke TV.
3. HP: buka **TV Probe**. TV harus menampilkan "TV ... ms" (bukan cermin layar HP).
4. Foto HP dan TV dalam satu bingkai, beberapa kali. Selisih angka = jeda.
5. Sambungkan mouse dan keyboard Bluetooth ke HP, gerakkan dan ketik.
6. Log: `adb logcat -d -s TvProbe`.

Selesai uji: `adb uninstall com.laksa.tvprobe`.
