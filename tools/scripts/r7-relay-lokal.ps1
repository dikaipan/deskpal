<#
.SYNOPSIS
    Menjalankan deskpal-relay di laptop ini untuk mencoba R7 di jaringan lokal, sebelum ada VPS.
    Pertama kali: membuat sertifikat sendiri dan mencetak kode HP serta kode laptop (sekali saja).

.EXAMPLE
    .\tools\scripts\r7-relay-lokal.ps1                    # alamat IP dipilih otomatis
    .\tools\scripts\r7-relay-lokal.ps1 -Address 192.168.x.x
    .\tools\scripts\r7-relay-lokal.ps1 -NewCode           # cetak sepasang kode baru
#>
param([string]$Address, [int]$Port = 47900, [switch]$NewCode)

$ErrorActionPreference = "Continue"
$root = Resolve-Path "$PSScriptRoot\..\.."
$data = "$env:LOCALAPPDATA\Deskpal-relay-lokal"
New-Item -ItemType Directory -Force $data | Out-Null

Push-Location "$root\rust"
cargo build -p relay --release --target x86_64-pc-windows-msvc
$built = $LASTEXITCODE
Pop-Location
if ($built -ne 0) { throw "relay gagal dibangun" }
$relay = "$root\rust\target\x86_64-pc-windows-msvc\release\deskpal-relay.exe"

if (-not $Address) {
    $Address = (Get-NetIPConfiguration | Where-Object { $_.IPv4DefaultGateway } |
        Select-Object -First 1).IPv4Address.IPAddress
    if (-not $Address) { throw "alamat IP tidak ditemukan; pakai -Address" }
}

if (-not (Test-Path "$data\cert.pem")) {
    $openssl = (Get-Command openssl -ErrorAction SilentlyContinue).Source
    if (-not $openssl) {
        $git = (Get-Command git -ErrorAction SilentlyContinue).Source
        if ($git) { $openssl = Join-Path (Split-Path (Split-Path $git)) "usr\bin\openssl.exe" }
    }
    if (-not $openssl -or -not (Test-Path $openssl)) { throw "openssl tidak ditemukan (ikut terpasang bersama Git)" }
    & $openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 3650 `
        -subj "/CN=deskpal-relay" -keyout "$data\key.pem" -out "$data\cert.pem" 2>$null
    if ($LASTEXITCODE -ne 0) { throw "sertifikat gagal dibuat" }
}

if ($NewCode -or -not (Test-Path "$data\devices.txt")) {
    & $relay enroll --devices "$data\devices.txt" --address "${Address}:$Port" --cert "$data\cert.pem" --name "HP"
    if ($LASTEXITCODE -ne 0) { throw "pendaftaran gagal" }
}

Write-Host "`nRelay di ${Address}:$Port. Bila Windows bertanya soal firewall, izinkan untuk jaringan privat. Ctrl+C untuk berhenti."
& $relay serve --listen "0.0.0.0:$Port" --cert "$data\cert.pem" --key "$data\key.pem" --devices "$data\devices.txt"
