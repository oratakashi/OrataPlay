# Membuat ulang contoh.apk dan keluaran aapt2 pembandingnya.
param([string]$Sdk = 'D:\Android\sdk')
$ErrorActionPreference = 'Stop'
$aapt2 = "$Sdk\build-tools\37.0.0\aapt2.exe"
$work = Join-Path ([IO.Path]::GetTempPath()) "orata-apk-$PID"
New-Item -ItemType Directory $work | Out-Null
$utf8 = New-Object Text.UTF8Encoding $false
function Invoke-Aapt2([string[]]$Arguments) {
    & $aapt2 @Arguments
    if ($LASTEXITCODE -ne 0) { throw "aapt2 gagal: $LASTEXITCODE" }
}
try {
    Invoke-Aapt2 @('compile', '--dir', "$PSScriptRoot\src\res", '-o', "$work\res.zip")
    Invoke-Aapt2 @('link', '-I', "$Sdk\platforms\android-37.0\android.jar", '--min-sdk-version', '28',
        '--manifest', "$PSScriptRoot\src\AndroidManifest.xml", '-o', "$PSScriptRoot\contoh.apk", "$work\res.zip")
    [Console]::OutputEncoding = $utf8
    foreach ($pair in @(@('AndroidManifest.xml', 'manifest.txt'), @('res/layout/utama.xml', 'layout.txt'))) {
        $lines = Invoke-Aapt2 @('dump', 'xmltree', "$PSScriptRoot\contoh.apk", '--file', $pair[0])
        [IO.File]::WriteAllText("$PSScriptRoot\$($pair[1])", ($lines -join "`n") + "`n", $utf8)
    }
    $lines = Invoke-Aapt2 @('dump', 'resources', "$PSScriptRoot\contoh.apk")
    [IO.File]::WriteAllText("$PSScriptRoot\resources.txt", ($lines -join "`n") + "`n", $utf8)
} finally {
    Remove-Item -Recurse -Force $work
}
