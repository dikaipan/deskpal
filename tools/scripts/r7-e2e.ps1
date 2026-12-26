<#
.SYNOPSIS
    Uji ujung ke ujung R7 di PC ini: deskpal-relay sungguhan, jembatan HP (Kotlin, di JVM)
    dan jembatan client Windows (Rust), semuanya lewat loopback. Sertifikat tes, bukan produksi.
#>
$ErrorActionPreference = "Continue"
$root = Resolve-Path "$PSScriptRoot\..\.."
$work = Join-Path ([IO.Path]::GetTempPath()) "deskpal-r7-$PID"
New-Item -ItemType Directory -Force $work | Out-Null
$certs = "$root\rust\crates\relay\tests\certs"
$relay = "$root\rust\target\x86_64-pc-windows-msvc\debug\deskpal-relay.exe"
$port = 47943
$server = $null
$phone = $null
try {
    Push-Location "$root\rust"
    cargo build -p relay --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw "relay gagal dibangun" }
    Pop-Location

    $out = & $relay enroll --devices "$work\devices.txt" --address "127.0.0.1:$port" --cert "$certs\leaf.pem"
    $phoneCode = $out | Where-Object { $_ -like "deskpal-hp/*" }
    $laptopCode = $out | Where-Object { $_ -like "deskpal-laptop/*" }
    $server = Start-Process $relay -PassThru -NoNewWindow -ArgumentList @(
        "serve", "--listen", "127.0.0.1:$port", "--cert", "`"$certs\leaf.pem`"",
        "--key", "`"$certs\leaf.key`"", "--devices", "`"$work\devices.txt`"")

    $status = "$work\status.txt" -replace '\\', '/'
    $stop = "$work\stop" -replace '\\', '/'
    $phone = Start-Process "$root\android-host\gradlew.bat" -PassThru -NoNewWindow -WorkingDirectory "$root\android-host" `
        -ArgumentList @(":app:r7Relay", "-q", "--args=`"$phoneCode $status $stop`"")
    $deadline = (Get-Date).AddMinutes(4)
    while (-not ((Test-Path "$work\status.txt") -and (Get-Content "$work\status.txt" -Raw) -like "Siap*")) {
        if ($phone.HasExited -or (Get-Date) -gt $deadline) { throw "HP tiruan tidak terdaftar di relay" }
        Start-Sleep -Milliseconds 500
    }

    Push-Location "$root\rust"
    $env:DESKPAL_E2E_CODE = $laptopCode
    cargo test -p client-win --target x86_64-pc-windows-msvc --lib relay::tests -- --ignored
    $result = $LASTEXITCODE
    Pop-Location
    if ($result -ne 0) { throw "uji jembatan gagal" }
    "LULUS: laptop -> relay -> HP, tiga aliran"
}
finally {
    Remove-Item Env:DESKPAL_E2E_CODE -ErrorAction SilentlyContinue
    New-Item -ItemType File -Force "$work\stop" | Out-Null
    if ($phone) { $phone.WaitForExit(30000) | Out-Null }
    if ($server -and -not $server.HasExited) { $server.Kill() }
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
