$ErrorActionPreference = "Stop"
[System.Diagnostics.Process]::GetCurrentProcess().PriorityClass = [System.Diagnostics.ProcessPriorityClass]::BelowNormal

$baseDir = Split-Path -Parent $PSScriptRoot
if (-not $baseDir) { $baseDir = "f:\STORM PS4 PKG SENDER" }
$filesDir = Join-Path $baseDir "Files"
$stageDir = Join-Path $env:TEMP ("STORM_PS4_STAGE_" + [guid]::NewGuid().ToString("N").Substring(0, 8))
$installerProjDir = Join-Path $baseDir "installer\StormInstaller"
$payloadZip = Join-Path $installerProjDir "Payload.zip"
$sevenZip = "F:\STORM SWITCH BOX\tools\7z.exe"

if (-not (Test-Path $filesDir)) { New-Item -ItemType Directory -Path $filesDir -Force | Out-Null }
New-Item -ItemType Directory -Path $stageDir -Force | Out-Null

$cargoTxt = Get-Content (Join-Path $baseDir "Cargo.toml") -Raw
$appVersion = "2.0.0"
if ($cargoTxt -match '(?m)^version\s*=\s*"([^"]+)"') { $appVersion = $Matches[1] }

$portableZipPath = Join-Path $filesDir "STORM_PS4_PKG_SENDER_${appVersion}_Portable.zip"
$outputSetupExePath = Join-Path $filesDir "STORM_PS4_PKG_SENDER_${appVersion}_Setup.exe"
$outputApkPath = Join-Path $filesDir "STORM_PS4_PKG_SENDER_${appVersion}.apk"

Write-Host "============================================================" -ForegroundColor Cyan
Write-Host "   STORM PS4 PKG SENDER $appVersion - RELEASE PIPELINE" -ForegroundColor Cyan
Write-Host "============================================================" -ForegroundColor Cyan

$signtool = (Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName)
$cert = $null
foreach ($loc in @('CurrentUser', 'LocalMachine')) {
    try {
        $store = [System.Security.Cryptography.X509Certificates.X509Store]::new('My', $loc)
        $store.Open('ReadOnly')
        $cert = $store.Certificates | Where-Object { $_.HasPrivateKey -and $_.Subject -like "*CN=STORM TEAM*" } | Select-Object -First 1
        $store.Close()
        if ($cert) { break }
    } catch { }
}
if (-not $cert) {
    $pfxPath = "F:\STORM ALL PROJECTS\.storm-secrets\STORM_TEAM.pfx"
    $propsPath = "F:\STORM ALL PROJECTS\.storm-secrets\storm_signing.properties"
    if ((Test-Path $pfxPath) -and (Test-Path $propsPath)) {
        Write-Host "Using PFX fallback check disabled for secret safety; install cert in store if missing." -ForegroundColor Yellow
    }
    throw "CRITICAL: CN=STORM TEAM certificate not found in certificate store!"
}
$certThumb = $cert.Thumbprint

function Invoke-StormSign([string]$FilePath) {
    $tsUrls = @("http://timestamp.digicert.com", "http://timestamp.sectigo.com", "http://tsa.starfieldtech.com")
    $signed = $false
    foreach ($ts in $tsUrls) {
        if ($signtool -and (Test-Path $signtool)) {
            & $signtool sign /fd SHA256 /tr $ts /td SHA256 /d "STORM PS4 PKG SENDER" /du "https://github.com/ReiKatari/STORM_PS4_PKG_SENDER" /sha1 $certThumb $FilePath
            if ($LASTEXITCODE -eq 0) { $signed = $true; break }
        }
    }
    if (-not $signed) {
        if ($signtool -and (Test-Path $signtool)) {
            & $signtool sign /fd SHA256 /d "STORM PS4 PKG SENDER" /du "https://github.com/ReiKatari/STORM_PS4_PKG_SENDER" /sha1 $certThumb $FilePath
        } else {
            Set-AuthenticodeSignature -FilePath $FilePath -Certificate $cert -HashAlgorithm SHA256 | Out-Null
        }
    }
}

try {
    # Step 1: Build Windows Rust release binary
    Write-Host "[1/5] Building Windows STORM PS4 PKG SENDER.exe (Rust Release)..." -ForegroundColor Yellow
    Push-Location $baseDir
    cargo build --release --bin storm_ps4_pkg_sender --jobs 3
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed" }
    Pop-Location

    $winExeSrc = Join-Path $baseDir "target\release\storm_ps4_pkg_sender.exe"
    if (-not (Test-Path $winExeSrc)) { throw "storm_ps4_pkg_sender.exe not found!" }

    # Step 2: Stage clean portable & installer payload
    Write-Host "[2/5] Staging Portable ZIP and Installer Payload..." -ForegroundColor Yellow
    $stagedExe = Join-Path $stageDir "STORM PS4 PKG SENDER.exe"
    Copy-Item $winExeSrc $stagedExe -Force
    New-Item -ItemType File -Path (Join-Path $stageDir ".portable") -Force | Out-Null

    $stageAssets = Join-Path $stageDir "assets"
    New-Item -ItemType Directory -Path $stageAssets -Force | Out-Null
    foreach ($af in @("icon.png", "icon_128.png", "AppIcon.ico")) {
        $src = Join-Path $baseDir "assets\$af"
        if (Test-Path $src) { Copy-Item $src (Join-Path $stageAssets $af) -Force }
    }

    $stageTools = Join-Path $stageDir "tools"
    New-Item -ItemType Directory -Path $stageTools -Force | Out-Null
    Get-ChildItem (Join-Path $baseDir "tools") -Force | Where-Object {
        $_.Name -notin @("gen_icon.py", "build_release.ps1")
    } | ForEach-Object {
        Copy-Item $_.FullName (Join-Path $stageTools $_.Name) -Recurse -Force
    }

    Invoke-StormSign $stagedExe
    Get-ChildItem $stageTools -Recurse -Filter *.exe | ForEach-Object {
        if ($_.Name -notlike "orbis-*") { Invoke-StormSign $_.FullName }
    }

    if (Test-Path $portableZipPath) { Remove-Item $portableZipPath -Force }
    if (Test-Path $payloadZip) { Remove-Item $payloadZip -Force }

    if (Test-Path $sevenZip) {
        & $sevenZip a -tzip -mx=7 -mmt=2 "-xr!*.pdb" $portableZipPath "$stageDir\*" | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "7z portable packaging failed" }
        # Installer payload omits .portable marker so standard mode behaves cleanly
        Remove-Item (Join-Path $stageDir ".portable") -Force -ErrorAction SilentlyContinue
        & $sevenZip a -tzip -mx=7 -mmt=2 "-xr!*.pdb" $payloadZip "$stageDir\*" | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "7z installer payload packaging failed" }
    } else {
        Compress-Archive -Path "$stageDir\*" -DestinationPath $portableZipPath -Force
        Remove-Item (Join-Path $stageDir ".portable") -Force -ErrorAction SilentlyContinue
        Compress-Archive -Path "$stageDir\*" -DestinationPath $payloadZip -Force
    }

    # Step 3: Build & sign StormInstaller
    Write-Host "[3/5] Building and signing StormInstaller..." -ForegroundColor Yellow
    if (Test-Path $outputSetupExePath) { Remove-Item $outputSetupExePath -Force }
    dotnet publish "$installerProjDir\StormInstaller.csproj" -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -p:IncludeNativeLibrariesForSelfExtract=true -p:EnableCompressionInSingleFile=true -m:1 /nr:false
    if ($LASTEXITCODE -ne 0) { throw "StormInstaller publish failed" }
    $instExe = Get-ChildItem "$installerProjDir\bin\Release\*\win-x64\publish\STORM_PS4_PKG_SENDER_${appVersion}_Setup.exe" | Select-Object -First 1 -ExpandProperty FullName
    if (-not $instExe) { throw "Published StormInstaller exe not found!" }
    Copy-Item $instExe $outputSetupExePath -Force
    Invoke-StormSign $outputSetupExePath

    # Step 4: Cross-compile Android Rust core (.so)
    Write-Host "[4/5] Cross-compiling libstorm_ps4_sender_core.so (arm64-v8a, x86_64)..." -ForegroundColor Yellow
    $ndkRoot = "C:\Users\ReiKa\AppData\Local\Android\Sdk\ndk\28.0.13004108"
    $ndkBin = "$ndkRoot\toolchains\llvm\prebuilt\windows-x86_64\bin"
    $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = "$ndkBin\aarch64-linux-android26-clang.cmd"
    $env:CC_aarch64_linux_android = "$ndkBin\aarch64-linux-android26-clang.cmd"
    $env:AR_aarch64_linux_android = "$ndkBin\llvm-ar.exe"
    $env:CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER = "$ndkBin\x86_64-linux-android26-clang.cmd"
    $env:CC_x86_64_linux_android = "$ndkBin\x86_64-linux-android26-clang.cmd"
    $env:AR_x86_64_linux_android = "$ndkBin\llvm-ar.exe"

    Push-Location $baseDir
    cargo build --release --lib --target aarch64-linux-android --jobs 3
    if ($LASTEXITCODE -ne 0) { throw "Android arm64 Rust build failed" }
    cargo build --release --lib --target x86_64-linux-android --jobs 3
    if ($LASTEXITCODE -ne 0) { throw "Android x86_64 Rust build failed" }
    Pop-Location

    $armDst = Join-Path $baseDir "android\app\src\main\jniLibs\arm64-v8a"
    $x64Dst = Join-Path $baseDir "android\app\src\main\jniLibs\x86_64"
    New-Item -ItemType Directory -Path $armDst -Force | Out-Null
    New-Item -ItemType Directory -Path $x64Dst -Force | Out-Null
    Copy-Item (Join-Path $baseDir "target\aarch64-linux-android\release\libstorm_ps4_sender_core.so") $armDst -Force
    Copy-Item (Join-Path $baseDir "target\x86_64-linux-android\release\libstorm_ps4_sender_core.so") $x64Dst -Force

    # Step 5: Build signed Android APK
    Write-Host "[5/5] Building signed Android APK..." -ForegroundColor Yellow
    foreach ($jdkCandidate in @("C:\Program Files\Android\openjdk\jdk-21.0.8", "C:\Program Files\Java\jdk-21")) {
        if (Test-Path $jdkCandidate) {
            $env:JAVA_HOME = $jdkCandidate
            $env:Path = "$env:JAVA_HOME\bin;$env:Path"
            break
        }
    }
    Push-Location (Join-Path $baseDir "android")
    .\gradlew.bat assembleRelease --no-build-cache --max-workers=3 "-Dorg.gradle.priority=low"
    if ($LASTEXITCODE -ne 0) { throw "Android Gradle build failed" }
    Pop-Location

    $apkSrc = Join-Path $baseDir "android\app\build\outputs\apk\release\app-release.apk"
    Copy-Item $apkSrc $outputApkPath -Force

    Write-Host "============================================================" -ForegroundColor Green
    Write-Host "RELEASE $appVersion COMPLETE!" -ForegroundColor Green
    Write-Host "  Setup:    $outputSetupExePath" -ForegroundColor Green
    Write-Host "  Portable: $portableZipPath" -ForegroundColor Green
    Write-Host "  APK:      $outputApkPath" -ForegroundColor Green
    Write-Host "============================================================" -ForegroundColor Green
} finally {
    if (Test-Path $payloadZip) { Remove-Item $payloadZip -Force -ErrorAction SilentlyContinue }
    if (Test-Path $stageDir) { Remove-Item $stageDir -Recurse -Force -ErrorAction SilentlyContinue }
}
