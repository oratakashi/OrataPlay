# Membuat ulang app.apk, APK contoh untuk program uji `App`.
param([string]$Sdk = 'D:\Android\sdk', [string]$Jdk = $env:JAVA_HOME)
$ErrorActionPreference = 'Stop'
$aapt2 = "$Sdk\build-tools\37.0.0\aapt2.exe"
$work = Join-Path ([IO.Path]::GetTempPath()) "orata-app-$PID"
New-Item -ItemType Directory $work | Out-Null
function Invoke-Aapt2([string[]]$Arguments) {
    & $aapt2 @Arguments
    if ($LASTEXITCODE -ne 0) { throw "aapt2 gagal: $LASTEXITCODE" }
}
try {
    Invoke-Aapt2 @('compile', '--dir', "$PSScriptRoot\res", '-o', "$work\res.zip")
    Invoke-Aapt2 @('link', '-I', "$Sdk\platforms\android-37.0\android.jar", '--min-sdk-version', '28',
        '--manifest', "$PSScriptRoot\AndroidManifest.xml", '-o', "$PSScriptRoot\app.apk", "$work\res.zip")
    # Bukan `aapt2 -A`: di Windows ia menulis `\` di nama entri.
    $jar = if ($Jdk) { "$Jdk\bin\jar.exe" } else { 'jar' }
    & $jar uf "$PSScriptRoot\app.apk" -C $PSScriptRoot assets
    if ($LASTEXITCODE -ne 0) { throw "jar gagal: $LASTEXITCODE" }
} finally {
    Remove-Item -Recurse -Force $work
}
