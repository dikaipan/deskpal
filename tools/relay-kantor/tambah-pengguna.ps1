# Mendaftarkan satu HP. Kode disimpan ke berkas, tidak ditampilkan di layar.
param([Parameter(Mandatory = $true)][ValidatePattern('^[A-Za-z0-9 ._-]{1,40}$')][string]$Nama, [string]$Folder)
$ErrorActionPreference = "Stop"
# Di Windows PowerShell 5.1 $PSScriptRoot belum terisi di nilai bawaan parameter.
if (-not $Folder) { $Folder = $PSScriptRoot }
$file = "$Folder\kode\$Nama.deskpal"
if (Test-Path $file) { throw "'$Nama' sudah terdaftar. Cabut dulu: .\cabut-pengguna.ps1 -Nama '$Nama'" }
$address = (Get-Content "$Folder\alamat.txt" -Raw).Trim()
$out = & "$Folder\deskpal-relay.exe" enroll --devices "$Folder\devices.txt" --address $address --cert "$Folder\cert.pem" --name $Nama
if ($LASTEXITCODE -ne 0) { throw "pendaftaran gagal" }
$out | Set-Content $file -Encoding UTF8
Write-Host "Undangan untuk '$Nama' ada di $file"
Write-Host "Orangnya membukanya di aplikasi laptop: Ketik alamat HP > Buka undangan internet."
Write-Host "Kirim hanya ke orangnya, lewat jalur pribadi, lalu hapus berkasnya bila sudah dipakai."
