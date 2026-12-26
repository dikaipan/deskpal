# ADR-024: Antarmuka dua bahasa (Indonesia, Inggris)

Tanggal: 2026-12-26. Status: dipakai. Diminta Han.

## Keputusan
- Teks ditulis berpasangan di tempat dipakai: `tr("Indonesia", "English")` (HP: `Lang.kt`; laptop:
  `lang.rs`, ditambah `trf!` untuk `format!`). Teks notifikasi tetap di `res/values` (Inggris) dan
  `res/values-in` (Indonesia).
- HP: bahasa per aplikasi milik Android (`LocaleManager`, API publik, Android 13+). Android 11-12
  mengikuti bahasa sistem; pilihannya disembunyikan di sana.
- Laptop: mengikuti bahasa tampilan Windows, bisa diganti di Pengaturan; disimpan di `language.txt`.

## Alasan
Tanpa dependency baru, dan dua kalimat tampak bersebelahan saat diubah.

## Konsekuensi
- Kalimat baru untuk pengguna harus memakai `tr`.
- Belum diterjemahkan: alat pengembang, keluaran CLI, angka statistik (Ctrl kanan + I), dan sebagian
  rincian kesalahan teknis.
- Bahasa ketiga perlu pindah ke berkas sumber daya.
