# Changelog

All notable changes to **Z-Converter** are documented in this file.

## [v1.0.1] - 2027-01-02

### Changes since version 1.0.0

#### Improvements
- **Inline Selected Files List**: Added a scrollable list directly in the main configuration view showing all selected audio files one below the other (with codec, sample rate, size, and quick removal), complementing the batch progress view and global progress bar.
- **Smaller Executable Size**: Enabled Rust release size optimizations (`opt-level = "z"`, LTO, single codegen unit, symbol stripping, `panic = "abort"`), reducing `Z-Converter.exe` from 42.3 MB to 34.78 MB while keeping FFmpeg 9.1 embedded.

#### Fixes
- **Single Window on Multi-File Right-Click**: Added `tauri-plugin-single-instance` so selecting multiple files in Windows Explorer and clicking **Z-Converter** merges all files into a single window instead of opening multiple windows.

## [v1.0.0] - 2026-12-29

### Added
- **Portable Windows Application**: Standalone `Z-Converter.exe` (~42.3 MB) powered by Rust + Tauri v2 with zero installer and zero external runtime dependencies (`.NET` / `Java` / `Electron` not required).
- **Embedded Self-Contained FFmpeg 9.1**: Ships with a `zstd`-compressed FFmpeg binary (105.47 MB → 30.51 MB) extracted automatically to `%LOCALAPPDATA%\Z-Converter\bin\ffmpeg.exe` on first launch, with automatic override if a custom `ffmpeg.exe` is placed next to `Z-Converter.exe`.
- **Pre-Configured Portable Folder**: Release archive ships with a ready-to-use `Z-Converter/` folder containing `desktop.ini` (Read-Only + Hidden + System) so the custom gold studio icon displays automatically in Windows Explorer upon extraction.
- **Native Windows 11/10 Explorer Integration**: Pure Rust COM shell extension adding a top-level right-click **Z-Converter** entry for single files, multi-selections, and folders. Cleanly isolated from Z-Tag (distinct CLSID & MSIX identity, zero InfoTip override). Installable/removable via Settings or `--install-explorer` / `--uninstall-explorer`.
- **Express Conversion (`Shift + Right-Click`)**: Hold `Shift` when launching from Windows Explorer to jump straight into conversion using the last selected format and quality while still prompting on file conflicts.
- **9 Output Formats / 24 Input Formats**:
  - Output: **FLAC** (`Level 0` → `8` + `Uncompressed`), **WAV** (`As Source`, `16-bit`, `24-bit`, `32-bit Float`), **MP3 (LAME)** (`CBR 320/256/192/128`, `VBR V0/V2/V4`), **M4A (AAC)** (`96`–`320 kbps`), **ALAC**, **AIFF**, **Ogg Vorbis** (`Q4`–`Q10`), **Opus** (`64`–`320 kbps VBR`), and **WavPack** (`0`–`3`).
  - Input: `FLAC`, `MP3`, `WAV`, `AIFF`, `AIF`, `AIFC`, `M4A`, `MP4`, `M4B`, `AAC`, `ALAC`, `OGG`, `OGA`, `OPUS`, `SPX`, `APE`, `WV`, `MPC`, `DSF`, `TTA`, `MKA`, `WMA`, `ASF`, `WEBM`.
- **Interactive File Conflict Prompt**: Defaults to **Ask** when destination files already exist, offering **Rename** (with editable filename field for single files or auto-numbered `(1)` suffixes for batches), **Overwrite**, or **Cancel**.
- **Crash-Safe Atomic Overwrites & Retries**: Encodes to a sibling temporary file and replaces the destination via Windows `MoveFileExW` with automatic backoff retries, never erasing an existing file on error or in-place re-encodes.
- **High-Precision Resampling & Smart Auto-Threads**: Applies `aresample` (`precision=28`, Kaiser window) with `triangular_hp` dithering when downsampling or converting to 16-bit, and automatically caps auto-threads to `4` for disk-heavy uncompressed formats (`WAV`, `AIFF`, `FLAC Uncompressed`).
- **Full Metadata & Cover Art Preservation**: Transfers ID-Tags and album art via `lofty` (prioritizing `ID3v2` over `APEv2` on MP3, Unicode `ID3v2` on WAV/AIFF, and binary `Cover Art` preservation on WavPack APEv2).
- **1-Click Presets, Skip Same Format & Safety**: Quick preset chips (`FLAC L5`, `FLAC Uncompressed`, `WAV 24-bit`, `MP3 320`, `M4A 256`, `Opus 192`), *Skip files already in target format* option, non-persisted *Delete source after conversion* checkbox, Windows completion notifications, optional auto-close on success, and clean post-conversion footer where `Convert >>` gives way to a primary **Close** button.
- **Bilingual Fluent Dark UI (EN / FR)**: Instant English ↔ French switching, version badge (`v.1.0`) in titlebar, animated progress bar, live size delta (`-XX%`), and JSON export/import (`zconv-settings.json`).
- **HD Gold Studio Icon**: Custom 1024×1024 vector-rendered logo and multi-size Windows icon (`16`–`256 px`).
