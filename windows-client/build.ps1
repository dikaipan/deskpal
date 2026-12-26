<#
.SYNOPSIS
    Build the Windows client with MSVC + CMake + Ninja from Visual Studio Build Tools.

.EXAMPLE
    .\windows-client\build.ps1                 # RelWithDebInfo
    .\windows-client\build.ps1 -Config Debug
#>
param(
    [ValidateSet("Debug", "RelWithDebInfo", "Release")] [string]$Config = "RelWithDebInfo",
    [switch]$Setup,
    [switch]$Tests,
    [ValidatePattern('^[A-Za-z0-9_-]*$')][string]$BuildName = ''
)

$ErrorActionPreference = "Stop"
$ClientDir = $PSScriptRoot
if (-not $BuildName) { $BuildName = $Config }
$BuildDir  = Join-Path $ClientDir "build\$BuildName"
if ($Setup -and $Config -ne 'Release') { throw 'Setup requires -Config Release' }
$setupOption = if ($Setup) { 'ON' } else { 'OFF' }
$testsOption = if ($Tests) { 'ON' } else { 'OFF' }
$devOption = if ($Config -eq 'Release') { 'OFF' } else { 'ON' }

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (-not (Test-Path $vswhere)) { throw "Visual Studio Build Tools not found (vswhere.exe missing)" }
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw "MSVC C++ tools not installed in Visual Studio Build Tools" }
$vcvars = Join-Path $vs "VC\Auxiliary\Build\vcvars64.bat"

# vcvars64 sets up cl.exe, the Windows SDK, and the CMake/Ninja bundled with Build Tools.
$cmd = "`"$vcvars`" >nul && cmake -S `"$ClientDir`" -B `"$BuildDir`" -G Ninja -DCMAKE_BUILD_TYPE=$Config -DDESKPAL_DEV_BUILD=$devOption -DDESKPAL_BUILD_SETUP=$setupOption -DDESKPAL_BUILD_TESTS=$testsOption && cmake --build `"$BuildDir`""
if ($Tests) { $cmd += " && ctest --test-dir `"$BuildDir`" --output-on-failure" }
# vcvars itself calls vswhere by name.
$env:PATH = "$(Split-Path $vswhere);$env:PATH"
# Compiler warnings go to stderr; in Windows PowerShell 5.1 that would abort the script under "Stop".
$ErrorActionPreference = "Continue"
cmd /c "$cmd 2>&1"
if ($LASTEXITCODE -ne 0) { throw "Build failed" }
"Built: $BuildDir\deskpal-client.exe"
