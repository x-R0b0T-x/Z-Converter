$ErrorActionPreference = "Stop"

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$OutZst = Join-Path $ProjectRoot "src-tauri\embedded\ffmpeg.exe.zst"
$TmpDir = Join-Path $env:TEMP "zconv_ffmpeg_dl"
$FallbackFfmpeg = "D:\Mes Documents\Mes logiciels\Medias\Audio\Ultimate Vocal Remover\ffmpeg.exe"

$RequiredEncoders = @(
    "flac", "libmp3lame", "aac", "alac", "libvorbis", "libopus",
    "wavpack", "pcm_s16le", "pcm_s24le", "pcm_f32le",
    "pcm_s16be", "pcm_s24be", "pcm_f32be"
)

function Test-FfmpegEncoders([string]$ExePath) {
    $encOut = & $ExePath -hide_banner -encoders 2>&1 | Out-String
    $missing = @()
    foreach ($enc in $RequiredEncoders) {
        if ($encOut -notmatch "\b$([regex]::Escape($enc))\b") {
            $missing += $enc
        }
    }
    if ($missing.Count -gt 0) {
        Write-Warning "Missing encoders in ${ExePath}: $($missing -join ', ')"
        return $false
    }
    Write-Host "Verified all $($RequiredEncoders.Count) required encoders in $ExePath"
    return $true
}

$FfmpegExe = $null

try {
    if (Test-Path $TmpDir) { Remove-Item $TmpDir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null

    Write-Host "Fetching latest GyanD/codexffmpeg essentials release metadata..."
    $release = Invoke-RestMethod -Uri "https://api.github.com/repos/GyanD/codexffmpeg/releases/latest" -Headers @{ "User-Agent" = "Z-Converter" } -TimeoutSec 30
    $asset = $release.assets | Where-Object { $_.name -like "*essentials_build.zip" } | Select-Object -First 1
    if (-not $asset) {
        throw "Could not find essentials_build.zip asset in latest GyanD/codexffmpeg release"
    }

    $ZipPath = Join-Path $TmpDir $asset.name
    Write-Host "Downloading $($asset.name) ($([math]::Round($asset.size / 1MB, 1)) MB)..."
    Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $ZipPath -Headers @{ "User-Agent" = "Z-Converter" } -TimeoutSec 300

    Write-Host "Extracting bin\ffmpeg.exe..."
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [System.IO.Compression.ZipFile]::OpenRead($ZipPath)
    try {
        $entry = $zip.Entries | Where-Object { $_.FullName -match "bin/ffmpeg\.exe$" } | Select-Object -First 1
        if (-not $entry) {
            throw "bin/ffmpeg.exe not found in archive"
        }
        $ExtractedExe = Join-Path $TmpDir "ffmpeg.exe"
        [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $ExtractedExe, $true)
    } finally {
        $zip.Dispose()
    }

    if (Test-FfmpegEncoders $ExtractedExe) {
        $FfmpegExe = $ExtractedExe
    } else {
        throw "Downloaded ffmpeg.exe is missing required encoders"
    }
} catch {
    Write-Warning "Download failed: $($_.Exception.Message)"
    if (Test-Path $FallbackFfmpeg) {
        Write-Host "Falling back to local FFmpeg: $FallbackFfmpeg"
        if (Test-FfmpegEncoders $FallbackFfmpeg) {
            $FfmpegExe = $FallbackFfmpeg
        } else {
            throw "Fallback FFmpeg is also missing required encoders"
        }
    } else {
        throw "No usable FFmpeg binary available"
    }
}

Write-Host "Compressing FFmpeg with zstd level 19..."
$IconGenDir = Join-Path $ProjectRoot "src-tauri\embedded"
New-Item -ItemType Directory -Force -Path $IconGenDir | Out-Null

Push-Location $ProjectRoot
try {
    & cargo run --release -p zconv-icon-gen -- --compress-ffmpeg $FfmpegExe $OutZst
    if ($LASTEXITCODE -ne 0) {
        throw "zconv-icon-gen compression failed with exit code $LASTEXITCODE"
    }
} finally {
    Pop-Location
}

if (Test-Path $TmpDir) { Remove-Item $TmpDir -Recurse -Force }
$zstSize = (Get-Item $OutZst).Length / 1MB
Write-Host ("Done! Embedded archive ready: {0} ({1:N2} MB)" -f $OutZst, $zstSize)
