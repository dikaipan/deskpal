# ADR-025: Undangan relay, kode HP dikirim lewat Wi-Fi

Status: diterima (diminta Han 2026-12-26).

## Masalah
Kode relay (ADR-022) terlalu panjang untuk disalin pemakai ke HP.

## Keputusan
- Admin membuat satu berkas `<nama>.airdesk` per pemakai (keluaran `airdesk-relay enroll`).
- Pemakai membukanya sekali di client Windows. Client menyimpan kode laptop (`relay.txt`) dan
  menahan kode HP (`relay-phone.txt`) sampai HP menerimanya.
- Pada sesi Wi-Fi berikutnya dengan HP tepercaya yang mengumumkan capability bit4, client mengirim
  `RELAY_OFFER`. HP menampilkan alamat server dan meminta persetujuan, lalu membalas `RELAY_RESULT`.
- HP menolak tawaran dari laptop yang tidak tepercaya ("sekali ini saja") dan dari sambungan relay.

## Akibat
- Kode HP berada sebentar sebagai teks biasa di folder data laptop dan di berkas undangan. Admin
  mengirim berkas lewat jalur pribadi; `cabut-pengguna.ps1` membatalkannya.
- Persetujuan diminta di layar HP; laptop tepercaya yang sedang mengendalikan layar bisa menekannya
  sendiri. Laptop itu sudah bisa mengubah pengaturan HP, jadi tidak ada hak baru.
- HP dan client lama mengabaikan pesan yang tidak dikenal.

## Tambahan 2026-12-26: pemasangan relay dari aplikasi desktop

Pemasang client membawa `airdesk-relay.exe` dan skrip `tools/relay-kantor` (fitur cargo `bundle-relay`, dinyalakan `package.ps1`). Tombol di Pengaturan menjalankan `menu-relay.ps1` (WinForms) dengan UAC. Berkas itu berada di folder pemasangan per pengguna, jadi program lain milik pengguna yang sama bisa mengubahnya sebelum dijalankan sebagai admin; diterima untuk PC server yang dikelola sendiri. Tanpa dependensi baru.
