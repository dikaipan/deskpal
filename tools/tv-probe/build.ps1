# Builds the T0 probe APK with the SDK build tools only (no Gradle). Output: build\tv-probe.apk
$ErrorActionPreference = 'Stop'
$sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { "$env:LOCALAPPDATA\Android\Sdk" }
$bt = "$sdk\build-tools\36.0.0"
$jar = "$sdk\platforms\android-36\android.jar"
$out = Join-Path $PSScriptRoot 'build'
New-Item -ItemType Directory -Force "$out\classes", "$out\dex" | Out-Null

function Invoke-Checked([scriptblock]$Command) {
    & $Command
    if ($LASTEXITCODE -ne 0) { throw "gagal ($LASTEXITCODE): $Command" }
}

Invoke-Checked { javac --release 17 -classpath $jar -d "$out\classes" "$PSScriptRoot\ProbeActivity.java" }
$classes = (Get-ChildItem "$out\classes" -Recurse -Filter *.class).FullName
Invoke-Checked { & "$bt\d8.bat" --lib $jar --min-api 30 --output "$out\dex" $classes }
Invoke-Checked { & "$bt\aapt2.exe" link -I $jar --manifest "$PSScriptRoot\AndroidManifest.xml" -o "$out\unsigned.apk" }
Invoke-Checked { jar uf "$out\unsigned.apk" -C "$out\dex" classes.dex }
Invoke-Checked { & "$bt\zipalign.exe" -f 4 "$out\unsigned.apk" "$out\aligned.apk" }
Invoke-Checked {
    & "$bt\apksigner.bat" sign --ks "$env:USERPROFILE\.android\debug.keystore" --ks-pass pass:android `
        --out "$out\tv-probe.apk" "$out\aligned.apk"
}
"OK: $out\tv-probe.apk"
