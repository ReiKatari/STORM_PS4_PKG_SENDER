param(
    [switch]$SkipQa
)

$ErrorActionPreference = "Stop"
[System.Diagnostics.Process]::GetCurrentProcess().PriorityClass = [System.Diagnostics.ProcessPriorityClass]::BelowNormal

$baseDir = Split-Path -Parent $PSScriptRoot
if (-not $baseDir) { $baseDir = (Get-Location).Path }
$filesDir = Join-Path $baseDir "Files"
$stageDir = Join-Path $env:TEMP ("STORM_PS4_STAGE_" + [guid]::NewGuid().ToString("N").Substring(0, 8))
$installerProjDir = Join-Path $baseDir "installer\StormInstaller"
$payloadZip = Join-Path $installerProjDir "Payload.zip"

$sevenZip = $env:SEVENZIP_PATH
if (-not $sevenZip -or -not (Test-Path $sevenZip)) {
    $cmd7z = Get-Command "7z.exe" -ErrorAction SilentlyContinue
    if ($cmd7z) { $sevenZip = $cmd7z.Source }
}
if (-not $sevenZip -or -not (Test-Path $sevenZip)) {
    foreach ($cand in @("$env:ProgramFiles\7-Zip\7z.exe", "${env:ProgramFiles(x86)}\7-Zip\7z.exe")) {
        if (Test-Path $cand) { $sevenZip = $cand; break }
    }
}

if (-not (Test-Path $filesDir)) { New-Item -ItemType Directory -Path $filesDir -Force | Out-Null }
New-Item -ItemType Directory -Path $stageDir -Force | Out-Null

$cargoTxt = Get-Content (Join-Path $baseDir "Cargo.toml") -Raw
$appVersion = ""
if ($cargoTxt -match '(?m)^version\s*=\s*"([^"]+)"') { $appVersion = $Matches[1] }
if ($appVersion -notmatch '^\d+\.\d+\.\d+$') {
    throw "CRITICAL: Invalid Cargo.toml version '$appVersion' (expected X.Y.Z without v prefix)"
}

$portableZipPath = Join-Path $filesDir "STORM_PS4_PKG_SENDER_${appVersion}_Portable.zip"
$outputSetupExePath = Join-Path $filesDir "STORM_PS4_PKG_SENDER_${appVersion}_Setup.exe"
$outputApkPath = Join-Path $filesDir "STORM_PS4_PKG_SENDER_${appVersion}.apk"
$sha256Path = Join-Path $filesDir "SHA256SUMS.txt"

Write-Host "============================================================" -ForegroundColor Cyan
Write-Host "   STORM PS4 PKG SENDER $appVersion - RELEASE PIPELINE" -ForegroundColor Cyan
Write-Host "============================================================" -ForegroundColor Cyan

# Step 0: Pre-flight QA Gate (version parity, JS syntax, i18n parity, unit tests)
if (-not $SkipQa) {
    Write-Host "[0/5] Running Pre-flight QA Gate..." -ForegroundColor Yellow

    $gradleTxt = Get-Content (Join-Path $baseDir "android\app\build.gradle.kts") -Raw
    if ($gradleTxt -notmatch ("versionName\s*=\s*`"" + [regex]::Escape($appVersion) + "`"")) {
        throw "Version mismatch: android/app/build.gradle.kts does not match $appVersion"
    }
    $csprojTxt = Get-Content (Join-Path $installerProjDir "StormInstaller.csproj") -Raw
    if ($csprojTxt -notmatch ("<Version>" + [regex]::Escape($appVersion) + "</Version>")) {
        throw "Version mismatch: StormInstaller.csproj does not match $appVersion"
    }
    $progTxt = Get-Content (Join-Path $installerProjDir "Program.cs") -Raw
    if ($progTxt -notmatch ("AppVersion\s*=\s*`"" + [regex]::Escape($appVersion) + "`"")) {
        throw "Version mismatch: StormInstaller/Program.cs does not match $appVersion"
    }
    $manifestTxt = Get-Content (Join-Path $installerProjDir "app.manifest") -Raw
    if ($manifestTxt -notmatch ("version=`"" + [regex]::Escape($appVersion) + "\.0`"")) {
        throw "Version mismatch: StormInstaller/app.manifest does not match $appVersion.0"
    }
    $appJsTxt = Get-Content (Join-Path $baseDir "ui\app.js") -Raw
    if ($appJsTxt -notmatch ("version:\s*`"" + [regex]::Escape($appVersion) + "`"")) {
        throw "Version mismatch: ui/app.js does not match $appVersion"
    }

    if (Get-Command node -ErrorAction SilentlyContinue) {
        foreach ($jsf in @("ui\app.js", "ui\i18n.js", "ui\guide.js")) {
            & node --check (Join-Path $baseDir $jsf)
            if ($LASTEXITCODE -ne 0) { throw "JS syntax check failed for $jsf" }
        }
        $i18nCheck = @"
const fs = require('fs');
const vm = require('vm');
const targetPath = process.argv[process.argv.length - 1];
const code = fs.readFileSync(targetPath, 'utf8');
const ctx = { window: {} };
vm.runInNewContext(code, ctx);
const dict = ctx.window.StormI18n && ctx.window.StormI18n.PACKS;
if (!dict || !dict.en) throw new Error('Missing StormI18n.PACKS.en');
const langs = Object.keys(dict);
if (langs.length !== 16) throw new Error('Expected 16 languages, got ' + langs.length);
const baseKeys = Object.keys(dict.en);
for (const l of langs) {
  const missing = baseKeys.filter(k => !(k in dict[l]));
  if (missing.length) throw new Error('Lang ' + l + ' missing keys: ' + missing.slice(0, 5).join(','));
}
console.log('i18n parity OK: ' + langs.length + ' languages x ' + baseKeys.length + ' keys');
"@
        $i18nCheck | & node - (Join-Path $baseDir "ui\i18n.js")
        if ($LASTEXITCODE -ne 0) { throw "i18n 16-language parity check failed" }
    }

    Push-Location $baseDir
    $prevWrapper = $env:RUSTC_WRAPPER
    $env:RUSTC_WRAPPER = ""
    $env:STORM_QA_SILENT_BG = "1"
    cargo test --jobs 3
    $testRc = $LASTEXITCODE
    $env:RUSTC_WRAPPER = $prevWrapper
    Pop-Location
    if ($testRc -ne 0) { throw "Pre-flight cargo test failed (exit $testRc)" }
}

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
    throw "CRITICAL: CN=STORM TEAM certificate with private key not found in CurrentUser/LocalMachine My store!"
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
            if ($LASTEXITCODE -ne 0) { throw "signtool failed for $FilePath (exit $LASTEXITCODE)" }
        } else {
            $sig = Set-AuthenticodeSignature -FilePath $FilePath -Certificate $cert -HashAlgorithm SHA256
            if ($sig.Status -ne 'Valid') { throw "Authenticode signing failed for ${FilePath}: $($sig.Status)" }
        }
    }
}

try {
    # Step 1: Build Windows Rust release binary
    Write-Host "[1/5] Building Windows STORM PS4 PKG SENDER.exe (Rust Release)..." -ForegroundColor Yellow
    Push-Location $baseDir
    $prevWrapper = $env:RUSTC_WRAPPER
    $env:RUSTC_WRAPPER = ""
    cargo build --release --bin storm_ps4_pkg_sender --jobs 3
    $buildRc = $LASTEXITCODE
    $env:RUSTC_WRAPPER = $prevWrapper
    Pop-Location
    if ($buildRc -ne 0) { throw "cargo build --release failed (exit $buildRc)" }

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

    # Sign strictly STORM-authored executables (never re-sign third-party tools/*.exe)
    Invoke-StormSign $stagedExe

    if (Test-Path $portableZipPath) { Remove-Item $portableZipPath -Force }
    if (Test-Path $payloadZip) { Remove-Item $payloadZip -Force }

    if ($sevenZip -and (Test-Path $sevenZip)) {
        & $sevenZip a -tzip -mx=7 -mmt=2 "-xr!*.pdb" $portableZipPath "$stageDir\*" | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "7z portable packaging failed" }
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
    $ndkRoot = $env:ANDROID_NDK_HOME
    if (-not $ndkRoot -or -not (Test-Path $ndkRoot)) {
        $sdkRoot = if ($env:ANDROID_SDK_ROOT) { $env:ANDROID_SDK_ROOT } elseif ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { Join-Path $env:LOCALAPPDATA "Android\Sdk" }
        $ndkRoot = Get-ChildItem (Join-Path $sdkRoot "ndk") -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName
    }
    if (-not $ndkRoot -or -not (Test-Path $ndkRoot)) {
        throw "CRITICAL: Android NDK not found. Set ANDROID_NDK_HOME or install NDK under Android SDK."
    }
    $ndkBin = Join-Path $ndkRoot "toolchains\llvm\prebuilt\windows-x86_64\bin"
    $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = "$ndkBin\aarch64-linux-android26-clang.cmd"
    $env:CC_aarch64_linux_android = "$ndkBin\aarch64-linux-android26-clang.cmd"
    $env:AR_aarch64_linux_android = "$ndkBin\llvm-ar.exe"
    $env:CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER = "$ndkBin\x86_64-linux-android26-clang.cmd"
    $env:CC_x86_64_linux_android = "$ndkBin\x86_64-linux-android26-clang.cmd"
    $env:AR_x86_64_linux_android = "$ndkBin\llvm-ar.exe"

    Push-Location $baseDir
    $prevWrapper = $env:RUSTC_WRAPPER
    $env:RUSTC_WRAPPER = ""
    cargo build --release --lib --target aarch64-linux-android --jobs 3
    if ($LASTEXITCODE -ne 0) { $env:RUSTC_WRAPPER = $prevWrapper; Pop-Location; throw "Android arm64 Rust build failed" }
    cargo build --release --lib --target x86_64-linux-android --jobs 3
    $x64Rc = $LASTEXITCODE
    $env:RUSTC_WRAPPER = $prevWrapper
    Pop-Location
    if ($x64Rc -ne 0) { throw "Android x86_64 Rust build failed" }

    $armDst = Join-Path $baseDir "android\app\src\main\jniLibs\arm64-v8a"
    $x64Dst = Join-Path $baseDir "android\app\src\main\jniLibs\x86_64"
    New-Item -ItemType Directory -Path $armDst -Force | Out-Null
    New-Item -ItemType Directory -Path $x64Dst -Force | Out-Null
    Copy-Item (Join-Path $baseDir "target\aarch64-linux-android\release\libstorm_ps4_sender_core.so") $armDst -Force
    Copy-Item (Join-Path $baseDir "target\x86_64-linux-android\release\libstorm_ps4_sender_core.so") $x64Dst -Force

    # Step 5: Build signed Android APK
    Write-Host "[5/5] Building signed Android APK..." -ForegroundColor Yellow
    if (-not $env:JAVA_HOME -or -not (Test-Path (Join-Path $env:JAVA_HOME "bin\java.exe"))) {
        $jdkCandidates = @(
            (Get-ChildItem "C:\Program Files\Android\openjdk" -Directory -ErrorAction SilentlyContinue | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName),
            (Get-ChildItem "C:\Program Files\Java" -Directory -Filter "jdk-21*" -ErrorAction SilentlyContinue | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName),
            (Get-ChildItem "C:\Program Files\Eclipse Adoptium" -Directory -Filter "jdk-21*" -ErrorAction SilentlyContinue | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName)
        )
        foreach ($jdkCandidate in $jdkCandidates) {
            if ($jdkCandidate -and (Test-Path (Join-Path $jdkCandidate "bin\java.exe"))) {
                $env:JAVA_HOME = $jdkCandidate
                $env:Path = "$env:JAVA_HOME\bin;$env:Path"
                break
            }
        }
    }
    Push-Location (Join-Path $baseDir "android")
    .\gradlew.bat assembleRelease --no-build-cache --max-workers=3 "-Dorg.gradle.priority=low"
    if ($LASTEXITCODE -ne 0) { Pop-Location; throw "Android Gradle build failed" }
    Pop-Location

    $apkSrc = Join-Path $baseDir "android\app\build\outputs\apk\release\app-release.apk"
    Copy-Item $apkSrc $outputApkPath -Force

    # Generate SHA256SUMS.txt
    $sumLines = foreach ($artifact in @($outputSetupExePath, $portableZipPath, $outputApkPath)) {
        $h = (Get-FileHash -Path $artifact -Algorithm SHA256).Hash.ToLowerInvariant()
        "$h  $(Split-Path -Leaf $artifact)"
    }
    Set-Content -Path $sha256Path -Value $sumLines -Encoding UTF8

    Write-Host "============================================================" -ForegroundColor Green
    Write-Host "RELEASE $appVersion COMPLETE!" -ForegroundColor Green
    Write-Host "  Setup:     $outputSetupExePath" -ForegroundColor Green
    Write-Host "  Portable:  $portableZipPath" -ForegroundColor Green
    Write-Host "  APK:       $outputApkPath" -ForegroundColor Green
    Write-Host "  Checksums: $sha256Path" -ForegroundColor Green
    Write-Host "============================================================" -ForegroundColor Green
} finally {
    if (Test-Path $payloadZip) { Remove-Item $payloadZip -Force -ErrorAction SilentlyContinue }
    if (Test-Path $stageDir) { Remove-Item $stageDir -Recurse -Force -ErrorAction SilentlyContinue }
}
