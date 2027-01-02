# Membuat ulang core.dex dan jawaban dari JVM. Jalankan kalau sumbernya berubah.
param(
    [string]$Jdk = 'D:\Android\jdk-21',
    [string]$Sdk = 'D:\Android\sdk'
)
$ErrorActionPreference = 'Stop'
$work = Join-Path ([IO.Path]::GetTempPath()) "orata-core-$PID"
New-Item -ItemType Directory $work, "$work\classes", "$work\dex" | Out-Null
$utf8 = New-Object Text.UTF8Encoding $false
$env:JAVA_HOME = $Jdk

function Invoke-Tool([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program gagal: $LASTEXITCODE" }
}

try {
    # Stub API tersembunyi, di depan android.jar di classpath dan tidak di-dex.
    Invoke-Tool "$Jdk\bin\javac.exe" (@('--release', '17', '-nowarn', '-cp', "$Sdk\platforms\android-37.0\android.jar", '-d', "$work\stubs") +
        (Get-ChildItem "$PSScriptRoot\stubs" -Recurse -Filter *.java).FullName)
    $sources = Get-ChildItem $PSScriptRoot -Filter *.java | Sort-Object Name
    Invoke-Tool "$Jdk\bin\javac.exe" (@('--release', '17', '-nowarn', '-encoding', 'UTF-8', '-cp', "$work\stubs;$Sdk\platforms\android-37.0\android.jar", '-d', "$work\classes") +
        $sources.FullName)
    Invoke-Tool "$Jdk\bin\java.exe" (@('-cp', "$Sdk\build-tools\37.0.0\lib\d8.jar", 'com.android.tools.r8.D8',
        '--min-api', '28', '--release', '--lib', "$Sdk\platforms\android-37.0\android.jar",
        '--output', "$work\dex") + (Get-ChildItem "$work\classes" -Filter *.class).FullName)
    Copy-Item "$work\dex\classes.dex" "$PSScriptRoot\core.dex"
    # Props, Loop, Parcels, Res, Xml, Theme, App, Services, Draw, Text, Transform, Pointer, Pipa, dan Clipboard memakai API Android, jawabannya ditulis tangan.
    foreach ($source in $sources | Where-Object BaseName -notin Props, Loop, Parcels, Res, Xml, Theme, App, Services, Launch, Icu, Draw, Text, Transform, Pointer, Pipa, Clipboard) {
        Push-Location $work
        $output = & "$Jdk\bin\java.exe" '-Dstdout.encoding=UTF-8' -cp "$work\classes" $source.BaseName
        Pop-Location
        if ($LASTEXITCODE -ne 0) { throw "$($source.BaseName) gagal di JVM" }
        [IO.File]::WriteAllText("$PSScriptRoot\$($source.BaseName).txt", ($output -join "`n") + "`n", $utf8)
    }
} finally {
    Remove-Item -Recurse -Force $work
}
