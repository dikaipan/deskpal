<#
.SYNOPSIS
    Menandatangani APK rilis Deskpal. Kata sandi diketik sendiri saat diminta dan tidak disimpan.

.DESCRIPTION
    Kunci ada di %USERPROFILE%\.deskpal\release.jks, di luar repo. Dibuat sekali; cadangkan
    berkas itu dan kata sandinya, karena pembaruan APK harus memakai kunci yang sama.

.EXAMPLE
    cd android-host; .\gradlew.bat assembleRelease; ..\tools\scripts\sign-apk.ps1
#>
$ErrorActionPreference = 'Stop'
$root = Split-Path (Split-Path $PSScriptRoot)
$sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { "$env:LOCALAPPDATA\Android\Sdk" }
$tools = "$sdk\build-tools\36.0.0"
$keytool = if ($env:JAVA_HOME) { "$env:JAVA_HOME\bin\keytool.exe" } else { 'keytool' }
$unsigned = "$root\android-host\app\build\outputs\apk\release\app-release-unsigned.apk"
if (-not (Test-Path $unsigned)) { throw 'APK rilis belum ada. Jalankan gradlew assembleRelease dulu.' }

$key = "$env:USERPROFILE\.deskpal\release.jks"
if (-not (Test-Path $key)) {
    New-Item -ItemType Directory -Force (Split-Path $key) | Out-Null
    Write-Host 'Membuat kunci rilis. Ketik kata sandi baru (minimal 6 karakter), dua kali.' -ForegroundColor Cyan
    & $keytool -genkeypair -keystore $key -storetype PKCS12 -alias deskpal -keyalg RSA -keysize 4096 -validity 10000 -dname 'CN=Deskpal, O=Laksa'
    if ($LASTEXITCODE -ne 0) { throw 'Kunci tidak jadi dibuat.' }
}

$out = "$root\rust\out\apk"
New-Item -ItemType Directory -Force $out | Out-Null
$aligned = "$out\aligned.apk"
$signed = "$out\deskpal-android.apk"
& "$tools\zipalign.exe" -f -p 4 $unsigned $aligned
if ($LASTEXITCODE -ne 0) { throw 'zipalign gagal.' }
Write-Host 'Ketik kata sandi kunci untuk menandatangani APK.' -ForegroundColor Cyan
& "$tools\apksigner.bat" sign --ks $key --ks-key-alias deskpal --out $signed $aligned
if ($LASTEXITCODE -ne 0) { throw 'Tanda tangan gagal.' }
Remove-Item $aligned
& "$tools\apksigner.bat" verify $signed
if ($LASTEXITCODE -ne 0) { throw 'Verifikasi gagal.' }
Write-Host "SELESAI: $signed" -ForegroundColor Green
