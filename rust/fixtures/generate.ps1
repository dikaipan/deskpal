<#
.SYNOPSIS
    Membuat ulang fixture R1 dari kode ASLI client C++ dan host Kotlin (docs/MERGE-PLAN.md).
    Jalankan hanya bila protokol berubah, lalu commit cpp.txt/kotlin.txt bersama perubahannya.

.EXAMPLE
    .\rust\fixtures\generate.ps1              # cpp.txt + kotlin.txt
    .\rust\fixtures\generate.ps1 -CppOnly
    .\rust\fixtures\generate.ps1 -CompareLocal  # bandingkan identitas+trust store nyata: C++ vs Rust (baca saja)
#>
param([switch]$CppOnly, [switch]$CompareLocal)

$ErrorActionPreference = "Continue"
$Fixtures = $PSScriptRoot
$Repo = (Resolve-Path "$Fixtures\..\..").Path
$Src = "$Repo\windows-client\src"
$Out = "$Repo\rust\target\fixtures-gen"
New-Item -ItemType Directory -Force $Out | Out-Null

# --- C++: dibangun dengan MSVC dari Build Tools, memakai sumber client apa adanya.
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw "MSVC C++ tools tidak ditemukan (Visual Studio Build Tools)" }
$env:PATH = "$(Split-Path $vswhere);$env:PATH"
$exe = "$Out\cpp_fixtures.exe"
$sources = @("$Fixtures\gen\cpp_fixtures.cpp", "$Src\security\Crypto.cpp", "$Src\security\TrustStore.cpp", "$Src\security\ClientIdentity.cpp") |
    ForEach-Object { "`"$_`"" }
$cl = "cl /nologo /std:c++20 /EHsc /O2 /utf-8 /DUNICODE /D_UNICODE /DNOMINMAX /I`"$Src`" $($sources -join ' ') " +
      "/Fo`"$Out\\`" /Fe`"$exe`" /link bcrypt.lib crypt32.lib ncrypt.lib shell32.lib ole32.lib"
cmd /c "`"$vs\VC\Auxiliary\Build\vcvars64.bat`" >nul && $cl 2>&1"
if ($LASTEXITCODE -ne 0) { throw "Build generator C++ gagal" }

if ($CompareLocal) {
    $cpp = & $exe dump-local
    if ($LASTEXITCODE -ne 0) { throw "C++ tidak bisa membaca trust store lokal" }
    Push-Location "$Repo\rust"
    $rust = cargo run -q -p link-security --example dump_local --target x86_64-pc-windows-msvc
    $code = $LASTEXITCODE
    Pop-Location
    if ($code -ne 0) { throw "Rust tidak bisa membaca identitas/trust store lokal" }
    $diff = Compare-Object @($cpp) @($rust) -CaseSensitive -SyncWindow 0
    $phones = @($cpp | Where-Object { $_ -like 'phone *' }).Count
    if ($diff) { $diff | Format-Table -AutoSize | Out-String -Width 200; throw "BERBEDA: Rust tidak membaca data C++ secara identik" }
    "COCOK: identitas dan $phones HP tepercaya terbaca identik oleh C++ dan Rust (tidak ada yang ditulis)."
    return
}

$cppText = & $exe fixtures
if ($LASTEXITCODE -ne 0) { throw "Generator C++ gagal" }
[IO.File]::WriteAllText("$Fixtures\cpp.txt", (($cppText -join "`n") + "`n"))
"cpp.txt: $(@($cppText).Count) fixture"

if ($CppOnly) { return }

# --- Kotlin: JVM check di android-host (tidak butuh HP).
Push-Location "$Repo\android-host"
& .\gradlew.bat -q :app:r1Fixtures "--args=$Fixtures\kotlin.txt"
$code = $LASTEXITCODE
Pop-Location
if ($code -ne 0) { throw "Generator Kotlin gagal" }
"kotlin.txt: $((Get-Content "$Fixtures\kotlin.txt").Count) fixture"
