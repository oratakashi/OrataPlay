# Membuat ulang framework.dex, kelas pengganti framework. Jalankan setelah mengubah sumber di folder ini.
param(
    [string]$Jdk = 'D:\Android\jdk-21',
    [string]$Sdk = 'D:\Android\sdk'
)
$ErrorActionPreference = 'Stop'
$work = Join-Path ([IO.Path]::GetTempPath()) "orata-framework-$PID"
New-Item -ItemType Directory $work, "$work\classes", "$work\dex" | Out-Null

function Invoke-Tool([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program gagal: $LASTEXITCODE" }
}

try {
    $sources = (Get-ChildItem -Recurse "$PSScriptRoot\java" -Filter *.java | Sort-Object FullName).FullName
    # Dikompilasi terhadap android.jar, supaya kelas java.* milik JDK tidak ikut terpakai.
    Invoke-Tool "$Jdk\bin\javac.exe" (@('-nowarn', '-encoding', 'UTF-8', '-source', '8', '-target', '8',
        '-bootclasspath', "$Sdk\platforms\android-37.0\android.jar", '-d', "$work\classes") + $sources)
    $classes = (Get-ChildItem -Recurse "$work\classes" -Filter *.class | Sort-Object FullName).FullName
    Invoke-Tool "$Jdk\bin\java.exe" (@('-cp', "$Sdk\build-tools\37.0.0\lib\d8.jar", 'com.android.tools.r8.D8',
        '--min-api', '28', '--no-desugaring', '--output', "$work\dex") + $classes)
    Copy-Item "$work\dex\classes.dex" "$PSScriptRoot\framework.dex"
} finally {
    Remove-Item -Recurse -Force $work
}
