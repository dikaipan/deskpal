# Relay Deskpal di PC sendiri

## Uji coba di PC rumah (jaringan yang sama)

1. Jalankan `.\tools\scripts\r7-relay-lokal.ps1` dan biarkan terminalnya terbuka.
2. Pertama kali saja, dua kode tercetak: kode HP (`deskpal-hp/...`) dan kode laptop (`deskpal-laptop/...`).
3. HP: Settings > Other networks, tempel kode HP, "Save and turn on".
4. Client: "Ketik alamat HP", tempel kode laptop, Sambungkan.

Kode berisi alamat IP PC. Bila IP berubah, jalankan lagi dengan `-NewCode`
(atau kunci IP-nya di router).

## Pindah ke PC server

Supaya bisa dipakai dari jaringan lain, PC server harus bisa dijangkau dari internet:

- IP publik di router di lokasi server (bukan CGNAT), tetap atau lewat DDNS. Tanyakan ke penyedia internet.
  Bila CGNAT, port forwarding tidak akan berfungsi; pakai VPS.
- Router meneruskan TCP 47900 ke PC server; IP lokal PC server dikunci.
- Windows Firewall di PC server mengizinkan `deskpal-relay.exe` (inbound TCP 47900).
- Izin pengelola jaringan di lokasi server: ini membuka satu port ke internet.

Buat paket di PC pengembang: `.\tools\scripts\r7-paket-server.ps1` menghasilkan
`dist\deskpal-relay-server.zip`. PC server tidak perlu Rust atau Git. Ekstrak di sana, lalu ikuti
`BACA.txt`: `pasang.ps1` sebagai Administrator memasang relay yang menyala sendiri saat Windows
dinyalakan; `tambah-pengguna.ps1` / `cabut-pengguna.ps1` mengelola HP. Kode dari PC rumah tidak
dipakai lagi.

Sudah diuji tanpa hak Administrator (`pasang.ps1 -Uji`): sertifikat, server TLS 1.3, tambah dan
cabut pengguna. Belum diuji: izin folder, aturan firewall, tugas otomatis, dan nyala ulang PC.

Pengguna menerima berkas `.deskpal` (ADR-025): dibuka sekali di client (Ketik alamat HP >
Buka undangan internet), lalu HP memintanya disetujui saat tersambung lewat Wi-Fi.
Belum dicoba di HP asli.

## Lewat aplikasi desktop

Tanpa zip: pasang Deskpal dengan `deskpal-setup-...exe`, lalu Pengaturan > "Server internet…". Jendelanya menjalankan skrip yang sama sebagai Administrator. Mencopot Deskpal tidak mematikan server; pakai "Lepas server" lebih dulu bila ingin dihentikan.
