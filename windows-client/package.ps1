<# Build and verify an unsigned Release candidate. Does not install or launch a session. #>
param()
$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'build.ps1') -Config Release -Setup -Tests -BuildName Release-ui
$build = Join-Path $PSScriptRoot 'build\Release-ui'
$output = Join-Path $PSScriptRoot 'out\0.9.0-m9'
New-Item -ItemType Directory -Force -Path $output | Out-Null
# Unique extraction folder: never remove a computed folder recursively.
$stage = Join-Path $build ('package-check-' + [Guid]::NewGuid().ToString('N'))
$process = Start-Process -FilePath (Join-Path $build 'deskpal-setup.exe') -ArgumentList @('--extract-only', ('"' + $stage + '"')) -WindowStyle Hidden -PassThru -Wait
if ($process.ExitCode -ne 0) { throw "Setup extraction failed: $($process.ExitCode)" }
foreach ($name in @('deskpal-client.exe', 'NOTICE.txt', 'uninstall.ps1')) {
    if (-not (Test-Path -LiteralPath (Join-Path $stage $name))) { throw "Missing payload: $name" }
}
if ((Get-FileHash (Join-Path $stage 'deskpal-client.exe')).Hash -ne (Get-FileHash (Join-Path $build 'deskpal-client.exe')).Hash) { throw 'Embedded client differs from Release build' }
$client = Join-Path $stage 'deskpal-client.exe'
$gateLog = Join-Path $stage 'release-gate.txt'
$gate = Start-Process -FilePath $client -ArgumentList @('--insecure-dev','--host','127.0.0.1') -WindowStyle Hidden -RedirectStandardOutput $gateLog -PassThru -Wait
$message = Get-Content -LiteralPath $gateLog -Raw
if ($gate.ExitCode -ne 2 -or "$message" -notmatch 'no unencrypted connection') { throw 'Release insecure-dev rejection failed' }
Remove-Item -LiteralPath $gateLog
# Parse uninstall code without executing it or changing installed applications.
$parseErrors = $null
$tokens = $null
[System.Management.Automation.Language.Parser]::ParseFile((Join-Path $stage 'uninstall.ps1'), [ref]$tokens, [ref]$parseErrors) | Out-Null
if ($parseErrors.Count) { throw 'Uninstall script has syntax errors' }
# Existing files must never be overwritten by extract-only.
$again = Start-Process -FilePath (Join-Path $build 'deskpal-setup.exe') -ArgumentList @('--extract-only', ('"' + $stage + '"')) -WindowStyle Hidden -PassThru -Wait
if ($again.ExitCode -ne 1) { throw 'Extraction must refuse an occupied destination' }
if ((Get-FileHash $client).Hash -ne (Get-FileHash (Join-Path $build 'deskpal-client.exe')).Hash) { throw 'Occupied extraction changed the client' }
Copy-Item -LiteralPath (Join-Path $build 'deskpal-setup.exe') -Destination (Join-Path $output 'deskpal-setup-0.9.0-m9-x64.exe') -Force
Copy-Item -LiteralPath (Join-Path $PSScriptRoot '..\NOTICE') -Destination (Join-Path $output 'NOTICE.txt') -Force
Copy-Item -LiteralPath (Join-Path $PSScriptRoot '..\docs\windows-distribution.md') -Destination (Join-Path $output 'README.md') -Force
$hash = Get-FileHash (Join-Path $output 'deskpal-setup-0.9.0-m9-x64.exe') -Algorithm SHA256
[IO.File]::WriteAllText((Join-Path $output 'SHA256SUMS.txt'), ($hash.Hash.ToLowerInvariant() + '  deskpal-setup-0.9.0-m9-x64.exe' + [Environment]::NewLine))
foreach ($name in @('deskpal-client.exe', 'NOTICE.txt', 'uninstall.ps1')) { Remove-Item -LiteralPath (Join-Path $stage $name) }
Remove-Item -LiteralPath $stage
Write-Output "Verified unsigned candidate: $output"
