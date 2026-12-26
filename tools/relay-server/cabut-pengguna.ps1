# Mencabut akses satu HP. Tanpa -Nama: tampilkan daftar.
param([string]$Nama, [string]$Folder)
$ErrorActionPreference = "Stop"
# Di Windows PowerShell 5.1 $PSScriptRoot belum terisi di nilai bawaan parameter.
if (-not $Folder) { $Folder = $PSScriptRoot }
$lines = @(Get-Content "$Folder\devices.txt" | Where-Object { $_ -and -not $_.StartsWith("#") })
if (-not $Nama) {
    if (-not $lines) { Write-Host "Belum ada pengguna." }
    foreach ($line in $lines) { Write-Host ($line -split ' ', 4)[3] }
    return
}
$found = @($lines | Where-Object { ($_ -split ' ', 4)[3] -eq $Nama })
if (-not $found) { throw "'$Nama' tidak terdaftar" }
foreach ($line in $found) {
    & "$Folder\deskpal-relay.exe" revoke --devices "$Folder\devices.txt" --id ($line -split ' ')[0]
    if ($LASTEXITCODE -ne 0) { throw "pencabutan gagal" }
}
Remove-Item "$Folder\kode\$Nama.deskpal" -ErrorAction SilentlyContinue
