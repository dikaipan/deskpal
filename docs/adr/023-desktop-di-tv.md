# ADR-023: Desktop di TV sebagai layar tambahan HP

- **Status:** Diusulkan (T1 dikerjakan atas permintaan Han; belum diverifikasi)
- **Tanggal:** 2026-12-26
- **Milestone:** TV-PLAN T1 (memajukan PLAN Phase 4)

## Context

Han ingin desktop AirDesk tampil di Smart TV tanpa laptop (docs/TV-PLAN.md). Han belum punya TV untuk menguji.

## Decision

- HP memperlakukan TV sebagai layar *presentation*. Layar virtual desktop yang sudah ada menggambar langsung ke `SurfaceView` di TV: tanpa encoder, tanpa jaringan AirDesk Link, tanpa perubahan AIDL atau modul privileged.
- TV terputus: layar virtual diarahkan ke `ImageReader` di HP sehingga aplikasi tetap terbuka.
- Satu tujuan pada satu waktu: selama desktop di TV, laptop mendapat `ERROR busy`; selama sesi laptop, layar TV menolak.
- Build debug punya layar TV tiruan (extra `simulate`).

## Consequences

- Kompatibilitas dan jeda bergantung pada Miracast HP dan TV. Keduanya belum diuji.
- Layar `TvActivity` harus tetap terbuka di HP; keluar darinya mengakhiri desktop di TV.
- Belum ada input dari keyboard/mouse fisik (T2) dan belum ada pengaturan suara (T3).
