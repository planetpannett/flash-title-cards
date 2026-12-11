# Flash Title Cards: one-click build of FlashTitleCards.exe and the setup .exe.
# Installs anything missing (Visual Studio C++ Build Tools, Rust) the first time, and downloads
# the portable ImageMagick that ships with the app.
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

# 4. ImageMagick (portable, Q16, 64-bit) - downloaded once and kept in build-cache\
Step 'Getting ImageMagick'
New-Item -ItemType Directory -Force build-cache | Out-Null
$magickDir = 'build-cache\magick'
if (-not (Test-Path "$magickDir\magick.exe")) {
    $headers = @{ 'User-Agent' = 'flash-title-cards-build' }
    if ($env:GITHUB_TOKEN) { $headers['Authorization'] = "Bearer $env:GITHUB_TOKEN" }
    $release = Invoke-RestMethod -Headers $headers 'https://api.github.com/repos/ImageMagick/ImageMagick/releases/latest'
    $asset = $release.assets | Where-Object { $_.name -match '-portable-Q16-x64\.7z$' } | Select-Object -First 1
    if (-not $asset) { throw "Couldn't find the portable ImageMagick in release $($release.tag_name)" }
    Write-Host "Downloading $($asset.name)"
    $archive = "build-cache\$($asset.name)"
    Invoke-WebRequest -Headers $headers $asset.browser_download_url -OutFile $archive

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
    # the archive may hold one top folder - use whichever folder has magick.exe in it
    $exeFound = Get-ChildItem -Path $unpack -Recurse -Filter magick.exe | Select-Object -First 1
    if (-not $exeFound) { throw 'magick.exe not found in the ImageMagick download' }
    if (Test-Path $magickDir) { Remove-Item -Recurse -Force $magickDir }
    Move-Item $exeFound.DirectoryName $magickDir
    Remove-Item -Recurse -Force $unpack -ErrorAction SilentlyContinue
    Remove-Item -Force $archive
}
# TitleCardMaker's resource limits
Copy-Item card-assets\policy.xml "$magickDir\policy.xml" -Force
& "$magickDir\magick.exe" -version | Select-Object -First 1

# 5. The app folder: FlashTitleCards.exe, magick\, assets\
Step 'Putting the app folder together'
$app = 'dist\app'
if (Test-Path $app) { Remove-Item -Recurse -Force $app }
New-Item -ItemType Directory -Force $app | Out-Null
Copy-Item target\release\FlashTitleCards.exe $app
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
