# Flash Title Cards: one-click build of FlashTitleCards.exe and the setup .exe.
# Installs anything missing (Visual Studio C++ Build Tools, Rust) the first time, and downloads
# the portable ImageMagick 6 that ships with the app.
#
#   dist\FlashTitleCards-Setup-<version>.exe   the installer (one file)
#   dist\app\                                  the app folder it installs (can be run as-is)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Set-Location $PSScriptRoot

function Refresh-Path {
    $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' +
                [Environment]::GetEnvironmentVariable('Path', 'User') + ';' +
                "$env:USERPROFILE\.cargo\bin"
}
function Have($cmd) { [bool](Get-Command $cmd -ErrorAction SilentlyContinue) }
function Step($text) { Write-Host "`n== $text" -ForegroundColor Cyan }

$wingetArgs = @('-e', '--accept-source-agreements', '--accept-package-agreements')
Refresh-Path

if (-not $env:CI) {
    # 1. Visual Studio C++ build tools (Rust uses Microsoft's linker)
    Step 'Checking C++ build tools'
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $hasVC = $false
    if (Test-Path $vswhere) {
        $hasVC = [bool](& $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
    }
    if (-not $hasVC) {
        Write-Host 'Installing Visual Studio C++ Build Tools (one-off, can take 10+ minutes)...'
        winget install --id Microsoft.VisualStudio.2022.BuildTools @wingetArgs --override '--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended'
    }

    # 2. Rust
    Step 'Checking Rust'
    if (-not (Have cargo)) {
        winget install --id Rustlang.Rustup @wingetArgs
        Refresh-Path
        rustup default stable-msvc
    }
}

$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"(.+)"' |
            Select-Object -First 1).Matches[0].Groups[1].Value

# 3. The app and the setup program
Step "Building Flash Title Cards $version"
cargo build --release --bin FlashTitleCards --bin FlashTitleCardsSetup
if ($LASTEXITCODE -ne 0) { throw 'The build failed - see the errors above' }

# 4. ImageMagick 6 (portable, Q16, 64-bit) - downloaded once and kept in build-cache\
#    TitleCardMaker's commands are written for ImageMagick 6 (`convert`); ImageMagick 7.1.2
#    refuses them. 6.9.13-34 and later move text anchored to the top of the card (gravity
#    north/northwest/northeast) up by a few pixels, which shifts Olivier's and Banner's titles,
#    so the version is pinned to the last one before that change.
$imVersion = '6.9.13-33'
Step "Getting ImageMagick $imVersion"
New-Item -ItemType Directory -Force build-cache | Out-Null
$magickDir = "build-cache\magick-$imVersion"
if (-not (Test-Path "$magickDir\convert.exe")) {
    $name = "ImageMagick-$imVersion-portable-Q16-x64.7z"
    $url = "https://github.com/ImageMagick/ImageMagick6/releases/download/$imVersion/$name"
    Write-Host "Downloading $name"
    $archive = "build-cache\$name"
    Invoke-WebRequest -Headers @{ 'User-Agent' = 'flash-title-cards-build' } $url -OutFile $archive

    # unpack: 7-Zip if it's there, otherwise the tiny standalone 7zr.exe from 7-zip.org
    $sevenZip = @("$env:ProgramFiles\7-Zip\7z.exe", "${env:ProgramFiles(x86)}\7-Zip\7z.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $sevenZip -and (Have 7z)) { $sevenZip = (Get-Command 7z).Source }
    if (-not $sevenZip) {
        $sevenZip = 'build-cache\7zr.exe'
        if (-not (Test-Path $sevenZip)) { Invoke-WebRequest 'https://www.7-zip.org/a/7zr.exe' -OutFile $sevenZip }
    }
    $unpack = 'build-cache\magick-unpack'
    if (Test-Path $unpack) { Remove-Item -Recurse -Force $unpack }
    & $sevenZip x $archive "-o$unpack" -y | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'Unpacking ImageMagick failed' }
    $exeFound = Get-ChildItem -Path $unpack -Recurse -Filter convert.exe | Select-Object -First 1
    if (-not $exeFound) { throw 'convert.exe not found in the ImageMagick download' }
    if (Test-Path $magickDir) { Remove-Item -Recurse -Force $magickDir }
    Move-Item $exeFound.DirectoryName $magickDir
    Remove-Item -Recurse -Force $unpack -ErrorAction SilentlyContinue
    Remove-Item -Force $archive
    # only convert.exe is used - leave the other tools out to keep the setup small
    foreach ($tool in 'compare', 'composite', 'conjure', 'identify', 'mogrify', 'montage', 'stream') {
        Remove-Item -Force "$magickDir\$tool.exe" -ErrorAction SilentlyContinue
    }
    Remove-Item -Force "$magickDir\ChangeLog.md" -ErrorAction SilentlyContinue
}
# TitleCardMaker's resource limits
Copy-Item card-assets\policy.xml "$magickDir\policy.xml" -Force
& "$magickDir\convert.exe" -version | Select-Object -First 1

# 4b. ONNX Runtime with DirectML (Sticker Cut's cut-outs on the graphics card, or the processor):
#     onnxruntime.dll, onnxruntime_providers_shared.dll and DirectML.dll, from the
#     onnxruntime-directml wheel on PyPI (a zip), kept in build-cache
$ortVersion = '1.24.4'
$ortDir = "build-cache\ort-$ortVersion"
if (-not (Test-Path "$ortDir\onnxruntime.dll")) {
    Step "Downloading ONNX Runtime $ortVersion (DirectML)"
    New-Item -ItemType Directory -Force 'build-cache\ort-dl' | Out-Null
    $meta = Invoke-RestMethod "https://pypi.org/pypi/onnxruntime-directml/$ortVersion/json"
    $wheel = $meta.urls | Where-Object { $_.filename -like '*cp312*win_amd64.whl' } | Select-Object -First 1
    if (-not $wheel) { throw 'No ONNX Runtime DirectML wheel found on PyPI' }
    $whl = "build-cache\ort-dl\$($wheel.filename)"
    Invoke-WebRequest $wheel.url -OutFile $whl
    $unz = 'build-cache\ort-dl\unz'
    if (Test-Path $unz) { Remove-Item -Recurse -Force $unz }
    # a wheel is a zip; Expand-Archive only takes the .zip name
    $zip = $whl -replace '\.whl$', '.zip'
    Copy-Item $whl $zip -Force
    Expand-Archive -Path $zip -DestinationPath $unz -Force
    New-Item -ItemType Directory -Force $ortDir | Out-Null
    foreach ($dll in 'onnxruntime.dll', 'onnxruntime_providers_shared.dll', 'DirectML.dll') {
        Copy-Item "$unz\onnxruntime\capi\$dll" "$ortDir\$dll" -Force
    }
}

# 5. The app folder: FlashTitleCards.exe, magick\, assets\, ONNX Runtime
Step 'Putting the app folder together'
$app = 'dist\app'
if (Test-Path $app) { Remove-Item -Recurse -Force $app }
New-Item -ItemType Directory -Force $app | Out-Null
Copy-Item target\release\FlashTitleCards.exe $app
# beside the exe, so Windows finds DirectML.dll when onnxruntime.dll loads it
Copy-Item "$ortDir\*.dll" $app
Copy-Item -Recurse $magickDir "$app\magick"
Copy-Item -Recurse card-assets "$app\assets"
Remove-Item "$app\assets\policy.xml" -ErrorAction SilentlyContinue

# 6. The setup, with the app folder packed inside it
Step 'Packing the setup'
$setup = "dist\FlashTitleCards-Setup-$version.exe"
if (Test-Path $setup) { Remove-Item -Force $setup }
$p = Start-Process -FilePath target\release\FlashTitleCardsSetup.exe -ArgumentList @('--pack', $app, $setup) -Wait -PassThru -NoNewWindow
if ($p.ExitCode -ne 0 -or -not (Test-Path $setup)) { throw 'Packing the setup failed' }

$mb = [math]::Round((Get-Item $setup).Length / 1MB, 1)
Write-Host "`nBuilt $setup ($mb MB)" -ForegroundColor Green
Write-Host '  - double-click it to install or update (no admin needed)'
Write-Host '  - add --silent to update without the wizard'
