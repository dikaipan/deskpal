# ADR-003: Fondasi Android host (M1)

- **Status:** Accepted (teknis, dalam batas PLAN §1)
- **Tanggal:** 2026-09-27
- **Milestone:** M1

## Context
M1 membangun skeleton `android-host` (app / privileged / aidl), onboarding Shizuku, proses privileged yang tetap hidup setelah UI ditutup, dan foreground service.

## Decision

### 1. Foreground service type: `connectedDevice`
- `HostService` memakai `android:foregroundServiceType="connectedDevice"` + izin `FOREGROUND_SERVICE_CONNECTED_DEVICE`.
- Syarat prasyarat Android 14+ untuk tipe ini dipenuhi oleh izin normal `CHANGE_WIFI_STATE` (tidak butuh dialog izin).
- **Tidak** memakai `dataSync` (dibatasi 6 jam/hari di Android 15) maupun `mediaProjection` (butuh dialog izin tiap sesi; kita memakai hak shell, bukan MediaProjection).

### 2. Shizuku UserService, mode daemon
- `PrivilegedService` (modul `privileged`) dijalankan Shizuku dengan `daemon(true)`, `processNameSuffix("privileged")`, `version(versionCode)`.
- Konstruktor `(Context)` → butuh Shizuku API ≥ 13; app menolak Shizuku yang lebih lama dengan pesan jelas.
- Proses daemon tetap hidup walau proses app mati. App me-rebind dengan backoff 1 s → 30 s selama sesi diinginkan.
- Menaikkan `versionCode` = daemon lama dihentikan dan diganti (pastikan kompatibilitas AIDL lewat kode transaksi tetap, lihat `IPrivilegedService.aidl`).

### 3. Batasan kode privileged
- Modul `privileged` hanya berisi: service Binder, probe kemampuan, dan wrapper hidden API (`hidden/HiddenApi.kt`). Tidak ada network/TLS/encoder/UI.

### 4. Versi toolchain (dipin)
| Komponen | Versi | Alasan |
|---|---|---|
| Gradle | 9.3.1 | sudah ada di laptop |
| Android Gradle Plugin | 8.13.2 | kompatibel dengan Android Studio terpasang; compileSdk maks 36 |
| Kotlin | 2.4.20 | terbaru stabil |
| Compose BOM | **2026.06.01** (Compose 1.11.4) | Compose 1.12 (BOM 2026.08+) mewajibkan compileSdk 37 + AGP 9.1 |
| compileSdk / targetSdk / minSdk | 36 / 36 / 30 | |
| Shizuku API + provider | 13.1.5 | |

Upgrade ke AGP 9.x + compileSdk 37 dijadwalkan tersendiri (ADR baru) saat Android Studio & SDK 37 terpasang.

## Consequences
- Wi-Fi lock `WIFI_MODE_FULL_LOW_LATENCY` hanya efektif penuh saat app di foreground dan layar menyala (perilaku Android). Dampak nyata terhadap latency saat layar HP mati harus diukur di M3; alternatif: `WIFI_MODE_FULL_HIGH_PERF` sebagai fallback.
- Setelah HP restart, user wajib menyalakan Shizuku lagi (PLAN §9). UI menampilkan instruksi.
- Daemon yang tertinggal (misalnya app di-uninstall) dihentikan oleh Shizuku; tombol "Hentikan proses" di UI juga tersedia.
