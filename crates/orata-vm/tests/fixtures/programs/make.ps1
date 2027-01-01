# Membuat ulang java.dex, kotlin.dex, dan jawaban dari JVM. Jalankan kalau sumbernya berubah.
param(
    [string]$Jdk = 'D:\Android\jdk-21',
    [string]$Sdk = 'D:\Android\sdk',
    [string]$Kotlinc = 'D:\Android\kotlinc-2.5.0'
)
$ErrorActionPreference = 'Stop'
$work = Join-Path ([IO.Path]::GetTempPath()) "orata-programs-$PID"
New-Item -ItemType Directory $work, "$work\java", "$work\kotlin", "$work\dex-java", "$work\dex-kotlin" | Out-Null
$utf8 = New-Object Text.UTF8Encoding $false
$env:JAVA_HOME = $Jdk

function Invoke-Tool([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program gagal: $LASTEXITCODE" }
}

function Get-Classes([string]$Folder) {
    (Get-ChildItem -Recurse $Folder -Filter *.class | Sort-Object FullName).FullName
}

# stdout dan exit code program di JVM.
function Write-Expected([string]$Dex, [string]$Class, [string]$Classpath) {
    $out = "$work\$Class.out"
    $process = Start-Process -FilePath "$Jdk\bin\java.exe" -NoNewWindow -Wait -PassThru `
        -ArgumentList '-Dstdout.encoding=UTF-8', '-cp', "`"$Classpath`"", $Class `
        -RedirectStandardOutput $out -RedirectStandardError "$work\$Class.err"
    $text = [IO.File]::ReadAllText($out, $utf8).Replace("`r`n", "`n")
    [IO.File]::WriteAllText("$PSScriptRoot\expected\$Class.txt", $text, $utf8)
    "$Dex $Class $($process.ExitCode)"
}

try {
    New-Item -ItemType Directory -Force "$PSScriptRoot\expected" | Out-Null
    $java = Get-ChildItem "$PSScriptRoot\java" -Filter *.java | Sort-Object Name
    Invoke-Tool "$Jdk\bin\javac.exe" (@('--release', '17', '-nowarn', '-encoding', 'UTF-8', '-d', "$work\java") +
        $java.FullName)
    Invoke-Tool "$Jdk\bin\java.exe" (@('-cp', "$Sdk\build-tools\37.0.0\lib\d8.jar", 'com.android.tools.r8.D8',
        '--min-api', '28', '--release', '--lib', "$Sdk\platforms\android-37.0\android.jar",
        '--output', "$work\dex-java") + (Get-Classes "$work\java"))
    Copy-Item "$work\dex-java\classes.dex" "$PSScriptRoot\java.dex"

    $kotlin = Get-ChildItem "$PSScriptRoot\kotlin" -Filter *.kt | Sort-Object Name
    Invoke-Tool "$Kotlinc\bin\kotlinc.bat" (@('-nowarn', '-d', "$work\kotlin") + $kotlin.FullName)
    $stdlib = "$Kotlinc\lib\kotlin-stdlib.jar"
    # R8 hanya membuang yang tidak dipakai, supaya stdlib yang masuk sekecil mungkin.
    $rules = @('-dontobfuscate', '-dontoptimize', '-dontwarn **') + ($kotlin | ForEach-Object {
            "-keep class $($_.BaseName) { public static void main(java.lang.String[]); }"
        })
    [IO.File]::WriteAllText("$work\rules.pro", ($rules -join "`n"), $utf8)
    Invoke-Tool "$Jdk\bin\java.exe" (@('-cp', "$Sdk\build-tools\37.0.0\lib\d8.jar", 'com.android.tools.r8.R8',
        '--min-api', '28', '--release', '--lib', "$Sdk\platforms\android-37.0\android.jar",
        '--pg-conf', "$work\rules.pro", '--output', "$work\dex-kotlin", $stdlib) + (Get-Classes "$work\kotlin"))
    Copy-Item "$work\dex-kotlin\classes.dex" "$PSScriptRoot\kotlin.dex"

    New-Item -ItemType Directory "$work\bench", "$work\dex-bench" | Out-Null
    Invoke-Tool "$Jdk\bin\javac.exe" @('--release', '17', '-d', "$work\bench", "$PSScriptRoot\bench\Bench.java")
    Invoke-Tool "$Jdk\bin\java.exe" (@('-cp', "$Sdk\build-tools\37.0.0\lib\d8.jar", 'com.android.tools.r8.D8',
        '--min-api', '28', '--release', '--lib', "$Sdk\platforms\android-37.0\android.jar",
        '--output', "$work\dex-bench") + (Get-Classes "$work\bench"))
    Copy-Item "$work\dex-bench\classes.dex" "$PSScriptRoot\bench\bench.dex"

    $list = @()
    $list += $java | ForEach-Object { Write-Expected 'java.dex' $_.BaseName "$work\java" }
    $list += $kotlin | ForEach-Object { Write-Expected 'kotlin.dex' $_.BaseName "$work\kotlin;$stdlib" }
    [IO.File]::WriteAllText("$PSScriptRoot\programs.txt", ($list -join "`n") + "`n", $utf8)
} finally {
    Remove-Item -Recurse -Force $work
}
