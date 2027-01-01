# Membuat ulang dispatch.dex dan jawaban dari JVM. Jalankan kalau sumbernya berubah.
param(
    [string]$Jdk = 'D:\Android\jdk-21',
    [string]$Sdk = 'D:\Android\sdk'
)
$ErrorActionPreference = 'Stop'
$work = Join-Path ([IO.Path]::GetTempPath()) "orata-dispatch-$PID"
New-Item -ItemType Directory $work, "$work\classes", "$work\dex" | Out-Null

function Invoke-Tool([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program gagal: $LASTEXITCODE" }
}

try {
    $sources = (Get-ChildItem -Recurse "$PSScriptRoot\src" -Filter *.java | Sort-Object FullName).FullName
    Invoke-Tool "$Jdk\bin\javac.exe" (@('--release', '21', '-d', "$work\classes") + $sources)
    $expected = & "$Jdk\bin\java.exe" -cp "$work\classes" demo.Main
    if ($LASTEXITCODE -ne 0) { throw "java gagal: $LASTEXITCODE" }
    [IO.File]::WriteAllText("$PSScriptRoot\expected.txt", ($expected -join "`n") + "`n")
    $classes = (Get-ChildItem -Recurse "$work\classes" -Filter *.class | Sort-Object FullName).FullName
    Invoke-Tool "$Jdk\bin\java.exe" (@('-cp', "$Sdk\build-tools\37.0.0\lib\d8.jar", 'com.android.tools.r8.D8',
        '--min-api', '28', '--lib', "$Sdk\platforms\android-37.0\android.jar", '--output', "$work\dex") + $classes)
    Copy-Item "$work\dex\classes.dex" "$PSScriptRoot\dispatch.dex"
} finally {
    Remove-Item -Recurse -Force $work
}
