# Membuat ulang fixture DEX dan hasil dexdump. Jalankan hanya kalau sumbernya berubah.
# Versi tool yang dipakai dicatat di docs/handbook/Setup Lingkungan.md.
param(
    [string]$Jdk = 'D:\Android\jdk-21',
    [string]$Sdk = 'D:\Android\sdk',
    [string]$Kotlin = 'D:\Android\kotlinc-2.5.0'
)
$ErrorActionPreference = 'Stop'
$java = "$Jdk\bin\java.exe"
$tools = "$Sdk\build-tools\37.0.0"
$android = "$Sdk\platforms\android-37.0\android.jar"
$work = Join-Path ([IO.Path]::GetTempPath()) "orata-fixture-$PID"
New-Item -ItemType Directory $work, "$work\classes" | Out-Null

function Invoke-Tool([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program gagal: $LASTEXITCODE" }
}

try {
    Invoke-Tool $java @('-cp', "$Kotlin\lib\kotlin-compiler.jar;$Kotlin\lib\kotlin-stdlib.jar;$Kotlin\lib\*",
        'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler', '-no-reflect', '-jvm-target', '21',
        '-d', "$work\classes", "$PSScriptRoot\src\Features.kt")
    Invoke-Tool "$Jdk\bin\javac.exe" @('-encoding', 'UTF-8', '--release', '21', '-g',
        '-d', "$work\classes", "$PSScriptRoot\src\Handles.java")
    $classes = (Get-ChildItem -Recurse "$work\classes" -Filter *.class).FullName

    # Min API dan versi DEX yang dihasilkannya. Versi 041 masih di balik flag eksperimen.
    foreach ($target in @(@(21, '035'), @(24, '037'), @(26, '038'), @(28, '039'), @(36, '041'))) {
        $api, $version = $target
        [string[]]$flags = if ($version -eq '041') { @('-Dcom.android.tools.r8.dexContainerExperiment=1') } else { @() }
        $out = "$work\$version"
        New-Item -ItemType Directory $out | Out-Null
        Invoke-Tool $java ($flags + @('-cp', "$tools\lib\d8.jar", 'com.android.tools.r8.D8',
            '--min-api', "$api", '--lib', $android, '--classpath', "$Kotlin\lib\kotlin-stdlib.jar",
            '--output', $out) + $classes)
        Copy-Item "$out\classes.dex" "$PSScriptRoot\d8-$version.dex"
    }

    # all-opcodes.dex dibuat oleh tes `all_opcodes_fixture_is_current`.
    foreach ($dex in Get-ChildItem $PSScriptRoot -Filter *.dex) {
        $text = "$work\$($dex.BaseName).txt"
        cmd /c "`"$tools\dexdump.exe`" -d `"$($dex.FullName)`" > `"$text`""
        if ($LASTEXITCODE -ne 0) { throw "dexdump gagal untuk $($dex.Name)" }
        # Hanya baris instruksi yang dipakai. Sisanya berisi path dan detail lain.
        $lines = [IO.File]::ReadAllLines($text) | ForEach-Object {
            if ($_ -match '^[0-9a-f]{6}: [^|]*\|([0-9a-f]{4}: .*)$') { $Matches[1] }
        }
        [IO.File]::WriteAllText("$PSScriptRoot\$($dex.BaseName).txt", ($lines -join "`n") + "`n")
    }
} finally {
    Remove-Item -Recurse -Force $work
}
