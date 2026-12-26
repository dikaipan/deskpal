<#
.SYNOPSIS
    Membuat pemasang Deskpal (unsigned) dan memeriksanya. Tidak memasang dan tidak membuka sesi HP.

.EXAMPLE
    .\rust\package.ps1
#>
$ErrorActionPreference = 'Stop'
# build.ps1 berpindah folder dan memakai "Continue" sendiri; dijalankan sebagai proses bagiannya.
& (Join-Path $PSScriptRoot 'build.ps1') -Release
$ErrorActionPreference = 'Stop'
# CARGO_TARGET_DIR dihormati, mis. saat relay yang sedang berjalan mengunci folder target biasa.
$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot 'target' }
$release = Join-Path $targetDir 'x86_64-pc-windows-msvc\release'
# Client dibangun ulang dengan relay di dalamnya; relay sudah dibangun langkah di atas.
$env:DESKPAL_RELAY_EXE = Join-Path $release 'deskpal-relay.exe'
Push-Location $PSScriptRoot
cargo build --release --target x86_64-pc-windows-msvc -p client-win --features bundle-relay
$built = $LASTEXITCODE
Pop-Location
Remove-Item Env:DESKPAL_RELAY_EXE
if ($built -ne 0) { throw 'Build client berisi relay gagal' }

$version = (Select-String -LiteralPath (Join-Path $PSScriptRoot 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$client = Join-Path $release 'deskpal-client-rs.exe'
$output = Join-Path $PSScriptRoot "out\$version"
New-Item -ItemType Directory -Force -Path $output | Out-Null
$name = "deskpal-setup-$version-x64.exe"
$setup = Join-Path $output $name
Copy-Item -LiteralPath $client -Destination $setup -Force

# Runtime MSVC harus statis: laptop tujuan tidak perlu redistributable.
if (Select-String -LiteralPath $setup -Pattern 'VCRUNTIME140' -SimpleMatch -Quiet) { throw 'Masih bergantung pada VCRUNTIME140.dll' }

# Folder unik: tidak pernah menghapus folder hasil hitungan secara rekursif.
$stage = Join-Path ([IO.Path]::GetTempPath()) ('deskpal-package-' + [Guid]::NewGuid().ToString('N'))
function Invoke-Extract { (Start-Process -FilePath $setup -ArgumentList @('--extract-only', ('"' + $stage + '"')) -WindowStyle Hidden -PassThru -Wait).ExitCode }
if ((Invoke-Extract) -ne 0) { throw 'Ekstraksi pemasang gagal' }
$files = 'deskpal-client.exe', 'NOTICE.txt', 'uninstall.ps1', 'deskpal-relay.exe', 'menu-relay.ps1', 'pasang.ps1', 'tambah-pengguna.ps1', 'cabut-pengguna.ps1', 'hapus.ps1'
foreach ($file in $files) {
    if (-not (Test-Path -LiteralPath (Join-Path $stage $file))) { throw "Isi paket kurang: $file" }
}
if ((Get-FileHash (Join-Path $stage 'deskpal-client.exe')).Hash -ne (Get-FileHash $client).Hash) { throw 'Client di paket berbeda dari build release' }
# Skrip uninstall hanya diperiksa sintaksnya, tidak dijalankan.
$tokens = $null
$parseErrors = $null
[System.Management.Automation.Language.Parser]::ParseFile((Join-Path $stage 'uninstall.ps1'), [ref]$tokens, [ref]$parseErrors) | Out-Null
if ($parseErrors.Count) { throw 'Skrip uninstall salah sintaks' }
if ((Invoke-Extract) -ne 1) { throw 'Ekstraksi ke folder terisi harus ditolak' }
foreach ($file in $files) { Remove-Item -LiteralPath (Join-Path $stage $file) }
Remove-Item -LiteralPath $stage

$hash = (Get-FileHash $setup -Algorithm SHA256).Hash.ToLowerInvariant()
[IO.File]::WriteAllText((Join-Path $output 'SHA256SUMS.txt'), "$hash  $name`r`n")
"Paket (unsigned): $setup"
