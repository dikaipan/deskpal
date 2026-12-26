# Membangun relay (runtime ditautkan statis) dan mengemasnya ke dist\deskpal-relay-server.zip.
$ErrorActionPreference = "Continue"
$root = (Resolve-Path "$PSScriptRoot\..\..").Path
Push-Location "$root\rust"
cargo build -p relay --release --target x86_64-pc-windows-msvc
$built = $LASTEXITCODE
Pop-Location
if ($built -ne 0) { throw "relay gagal dibangun" }

$ErrorActionPreference = "Stop"
$out = "$root\dist\deskpal-relay-server"
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item "$root\tools\relay-server\*", "$root\rust\target\x86_64-pc-windows-msvc\release\deskpal-relay.exe", "$root\NOTICE" $out -Force
Compress-Archive "$out\*" "$out.zip" -Force
Write-Host "Paket: $out.zip"
