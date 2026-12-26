#Requires -Version 5.1
<#
.SYNOPSIS
    Memasang deskpal-relay di PC kantor dan menyalakannya otomatis saat Windows menyala.
    Jalankan sebagai Administrator. Aman dijalankan ulang (memperbarui program; kode tetap berlaku).
.EXAMPLE
    powershell -ExecutionPolicy Bypass -File .\pasang.ps1 -Address kantor.contoh-ddns.net
.EXAMPLE
    .\pasang.ps1 -Address 127.0.0.1 -Folder C:\Temp\uji -Uji    # hanya siapkan berkas, tanpa mengubah sistem
#>
param(
    [Parameter(Mandatory = $true)][string]$Address,
    [int]$Port = 47900,
    [string]$Folder = "$env:ProgramData\DeskpalRelay",
    [switch]$Uji
)
$ErrorActionPreference = "Stop"
$task = "Deskpal Relay"

if (-not $Uji) {
    $me = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
    if (-not $me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw "Buka PowerShell sebagai Administrator, lalu jalankan lagi."
    }
}

New-Item -ItemType Directory -Force $Folder, "$Folder\log", "$Folder\kode" | Out-Null
if (-not $Uji) {
    # SID tetap sama di Windows berbahasa apa pun: Administrators, SYSTEM, LOCAL SERVICE.
    icacls $Folder /inheritance:r /grant "*S-1-5-32-544:(OI)(CI)F" "*S-1-5-18:(OI)(CI)F" "*S-1-5-19:(OI)(CI)RX" | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "izin folder gagal diatur" }
    icacls "$Folder\log" /grant "*S-1-5-19:(OI)(CI)M" | Out-Null
    icacls "$Folder\kode" /inheritance:r /grant "*S-1-5-32-544:(OI)(CI)F" "*S-1-5-18:(OI)(CI)F" | Out-Null

    # Hentikan pemasangan lama supaya programnya bisa ditimpa.
    Stop-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue
    Get-Process deskpal-relay -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -eq "$Folder\deskpal-relay.exe" } | Stop-Process -Force
    Start-Sleep -Seconds 1
}
Copy-Item "$PSScriptRoot\deskpal-relay.exe" $Folder -Force

if (-not (Test-Path "$Folder\cert.pem")) {
    # Sertifikat sendiri dengan .NET bawaan Windows; kode memuat sidik jarinya.
    # [NullString]: $null biasa menjadi nama kosong, sehingga kunci tersimpan permanen di Windows.
    function ConvertTo-Pem([string]$label, [byte[]]$der) {
        $body = [Convert]::ToBase64String($der) -replace '(.{64})', "`$1`n"
        "-----BEGIN $label-----`n$($body.TrimEnd())`n-----END $label-----`n"
    }
    $options = New-Object Security.Cryptography.CngKeyCreationParameters
    $options.ExportPolicy = [Security.Cryptography.CngExportPolicies]::AllowPlaintextExport
    $key = [Security.Cryptography.CngKey]::Create([Security.Cryptography.CngAlgorithm]::ECDsaP256, [NullString]::Value, $options)
    $ecdsa = New-Object Security.Cryptography.ECDsaCng($key)
    $request = New-Object Security.Cryptography.X509Certificates.CertificateRequest(
        "CN=deskpal-relay", $ecdsa, [Security.Cryptography.HashAlgorithmName]::SHA256)
    $now = [DateTimeOffset]::UtcNow
    $cert = $request.CreateSelfSigned($now.AddDays(-1), $now.AddYears(10))
    $pkcs8 = $key.Export([Security.Cryptography.CngKeyBlobFormat]::Pkcs8PrivateBlob)
    [IO.File]::WriteAllText("$Folder\key.pem", (ConvertTo-Pem "PRIVATE KEY" $pkcs8))
    [IO.File]::WriteAllText("$Folder\cert.pem", (ConvertTo-Pem "CERTIFICATE" $cert.RawData))
}
if (-not (Test-Path "$Folder\devices.txt")) { New-Item -ItemType File "$Folder\devices.txt" | Out-Null }
[IO.File]::WriteAllText("$Folder\alamat.txt", "${Address}:$Port")
Copy-Item "$PSScriptRoot\tambah-pengguna.ps1", "$PSScriptRoot\cabut-pengguna.ps1", "$PSScriptRoot\hapus.ps1" $Folder -Force

$exe = "$Folder\deskpal-relay.exe"
$serve = "`"$exe`" serve --listen 0.0.0.0:$Port --cert `"$Folder\cert.pem`" --key `"$Folder\key.pem`" --devices `"$Folder\devices.txt`""
if ($Uji) {
    Write-Host "Berkas uji siap di $Folder. Perintah server: $serve"
    return
}

Get-NetFirewallRule -DisplayName $task -ErrorAction SilentlyContinue | Remove-NetFirewallRule
New-NetFirewallRule -DisplayName $task -Direction Inbound -Action Allow -Protocol TCP -LocalPort $Port -Program $exe -Profile Any | Out-Null

$action = New-ScheduledTaskAction -Execute "cmd.exe" -Argument "/c `"$serve >> `"$Folder\log\relay.log`" 2>&1`""
$trigger = New-ScheduledTaskTrigger -AtStartup
$principal = New-ScheduledTaskPrincipal -UserId "NT AUTHORITY\LOCAL SERVICE" -LogonType ServiceAccount
$settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 999 `
    -RestartInterval (New-TimeSpan -Minutes 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable
Register-ScheduledTask -TaskName $task -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Force | Out-Null
Start-ScheduledTask -TaskName $task

Start-Sleep -Seconds 3
if (Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue) {
    Write-Host "Relay menyala di port $Port dan akan menyala sendiri tiap Windows dinyalakan."
    Write-Host "Berikutnya: .\tambah-pengguna.ps1 -Nama <nama>  (di $Folder)"
    Write-Host "Ingat: matikan mode tidur PC ini, dan teruskan port $Port di router."
} else {
    Write-Warning "Relay belum mendengarkan. Lihat $Folder\log\relay.log"
}
