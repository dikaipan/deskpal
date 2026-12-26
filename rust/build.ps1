<#
.SYNOPSIS
    Build dan cek workspace Rust Deskpal (ADR-018): format, clippy, tes, build.

.EXAMPLE
    .\rust\build.ps1              # fmt --check, clippy, test, build debug
    .\rust\build.ps1 -Release     # sama, build release
    .\rust\build.ps1 -Fix         # rapikan format dulu, lalu cek
#>
param(
    [switch]$Release,
    [switch]$Fix
)

# Cargo menulis progres ke stderr; di Windows PowerShell 5.1 "Stop" akan menganggapnya error.
$ErrorActionPreference = "Continue"
Set-Location $PSScriptRoot   # rust-toolchain.toml di folder ini memilih toolchain 1.100.0-msvc

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw "cargo tidak ditemukan. Pasang rustup dari https://rustup.rs" }

function Invoke-Step([string]$Name, [string[]]$CargoArgs) {
    Write-Host "==> $Name" -ForegroundColor Cyan
    & cargo @CargoArgs
    if ($LASTEXITCODE -ne 0) { throw "Gagal: $Name (cargo $($CargoArgs -join ' '))" }
}

$target = @('--target', 'x86_64-pc-windows-msvc')
$profile = if ($Release) { @('--release') } else { @() }

if ($Fix) { Invoke-Step 'fmt' @('fmt', '--all') }
Invoke-Step 'fmt --check' @('fmt', '--all', '--check')
Invoke-Step 'clippy' (@('clippy', '--workspace', '--all-targets') + $target + $profile + @('--', '-D', 'warnings'))
Invoke-Step 'test' (@('test', '--workspace') + $target + $profile)
Invoke-Step 'build' (@('build', '--workspace') + $target + $profile)

$dir = if ($Release) { 'release' } else { 'debug' }
"Built: $PSScriptRoot\target\x86_64-pc-windows-msvc\$dir\deskpal-client-rs.exe"
"Built: $PSScriptRoot\target\x86_64-pc-windows-msvc\$dir\deskpal-relay.exe"
