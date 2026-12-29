<div align="center">
  <img src="assets/zconverter-logo-1024.png" alt="Z-Converter Logo" width="220" />
  <h1>Z-Converter</h1>
  <p><strong>Free, Fast &amp; Portable Audio Format Converter for Windows 11 / 10</strong></p>
  <p><em>Companion to <a href="https://github.com/x-R0b0T-x/Z-Tag">Z-Tag</a> — a standalone Rust + Tauri v2 desktop converter with native Windows Explorer right-click integration and embedded FFmpeg. Zero installer, zero DSP bloat, zero external runtimes.</em></p>

  <p>
    <a href="https://github.com/x-R0b0T-x/Z-Converter/releases/latest"><img alt="Download Z-Converter v1.0 Portable ZIP" src="https://img.shields.io/badge/DOWNLOAD_v1.0-PORTABLE_WINDOWS-F59E0B?style=for-the-badge&logo=windows&logoColor=1B0D03&labelColor=0D0D14"></a>
    &nbsp;
    <a href="https://github.com/x-R0b0T-x/Z-Converter/stargazers"><img alt="GitHub Stars" src="https://img.shields.io/github/stars/x-R0b0T-x/Z-Converter?style=for-the-badge&logo=github&color=60CDFF&labelColor=0D0D14"></a>
  </p>

  <p>
    <img alt="Windows 11/10 x64" src="https://img.shields.io/badge/Platform-Windows_11%2F10_x64-0078D4?style=flat-square&logo=windows&logoColor=white">
    <img alt="Portable ~42.3 MB" src="https://img.shields.io/badge/Portable_EXE-~42.3_MB_(Zero_Installer)-F59E0B?style=flat-square&labelColor=14101C">
    <img alt="Rust + Tauri v2" src="https://img.shields.io/badge/Built_With-Rust_%2B_Tauri_v2-DEA584?style=flat-square&logo=rust&logoColor=white&labelColor=14101C">
    <img alt="24 Input / 9 Output Formats" src="https://img.shields.io/badge/Formats-24_In_%2F_9_Out-34D399?style=flat-square&labelColor=14101C">
    <img alt="Multi-Core Parallel" src="https://img.shields.io/badge/Engine-Multi--Core_Parallel-60CDFF?style=flat-square&labelColor=14101C">
    <img alt="Shift+Right-Click Express" src="https://img.shields.io/badge/Explorer-Shift%2BRight--Click_Express-B34DFF?style=flat-square&labelColor=14101C">
    <img alt="EN / FR" src="https://img.shields.io/badge/Languages-English_%7C_Français-00C2FF?style=flat-square&labelColor=14101C">
    <img alt="License GPL v3" src="https://img.shields.io/badge/License-GPL--3.0-B34DFF?style=flat-square&labelColor=14101C">
  </p>
</div>

---

## Screenshots

<div align="center">
  <table>
    <tr>
      <td align="center" width="50%">
        <img src="assets/screenshots/01-main-converter.png" alt="Z-Converter Main Converter & 1-Click Presets" width="100%" /><br />
        <sub><strong>Main Converter &amp; 1-Click Quality Presets</strong></sub>
      </td>
      <td align="center" width="50%">
        <img src="assets/screenshots/02-format-selector.png" alt="Z-Converter 9 Lossless & Lossy Output Formats" width="100%" /><br />
        <sub><strong>9 Lossless &amp; Lossy Output Formats</strong></sub>
      </td>
    </tr>
    <tr>
      <td align="center" width="50%">
        <img src="assets/screenshots/03-batch-progress.png" alt="Z-Converter Multi-Core Parallel Conversion Progress" width="100%" /><br />
        <sub><strong>Multi-Core Parallel Conversion &amp; Size Savings</strong></sub>
      </td>
      <td align="center" width="50%">
        <img src="assets/screenshots/04-french-settings.png" alt="Z-Converter French UI and Windows 11 Explorer Integration" width="100%" /><br />
        <sub><strong>French UI &amp; Windows 11 Explorer Integration</strong></sub>
      </td>
    </tr>
  </table>
</div>

---

## Why Z-Converter?

Converting music between lossless and lossy formats shouldn't require bloated paid suites, noisy DSP racks, or complicated installers.

**Z-Converter** focuses purely on fast, clean, reliable audio conversion inside one portable Windows executable built in **Rust**:

- **True Single-File Portability**: Extract `Z-Converter.v1.0.zip` anywhere (SSD, HDD, USB drive) — you immediately get the `Z-Converter` folder with its custom gold studio icon (`desktop.ini`), **no installer**, and **zero `.NET`, Java, or Electron** runtime.
- **Self-Contained FFmpeg Engine**: Embeds a `zstd`-compressed FFmpeg 9.1 binary extracted automatically to `%LOCALAPPDATA%\Z-Converter\bin\ffmpeg.exe` on first launch. Place your own `ffmpeg.exe` beside `Z-Converter.exe` anytime to override it.
- **Native Windows 11 / 10 Explorer Integration**: Embeds a pure Rust COM shell extension adding a **top-level right-click `Z-Converter` entry** for single files, multi-selections, and entire folders. Coexists seamlessly alongside **[Z-Tag](https://github.com/x-R0b0T-x/Z-Tag)** without touching its menu entries or InfoTip tooltips.
- **Express Conversion (`Shift + Right-Click`)**: Hold **`Shift`** while clicking **`Z-Converter`** in Explorer to skip the setup screen and convert immediately with your last used format and quality (still prompting cleanly if output files already exist).
- **Safe Atomic Overwrites & Smart Conflict Prompt**:
  - Defaults to **Ask** when a destination file already exists, offering **Rename** (editable filename for single conflicts or auto-numbered `(1)` for batches), **Overwrite**, or **Cancel**.
  - Encodes to a sibling temporary file first and finalizes via Windows `MoveFileExW` with automatic retries — never erasing an existing file on error or safe in-place re-encodes.
- **High-Precision Resampling & Smart Auto-Threads**:
  - Uses high-precision `aresample` (`precision=28`, Kaiser window) with `triangular_hp` dithering when downsampling or targeting 16-bit output.
  - Auto mode smartly caps parallelism to **4 threads** for disk-heavy uncompressed formats (`WAV`, `AIFF`, `FLAC Uncompressed`) and up to **16 threads** for compressed formats.
- **Full Metadata & Cover Art Preservation**: Automatically transfers ID-Tags and embedded album artwork via `lofty` (prioritizes `ID3v2` over `APEv2` on MP3, writes Unicode `ID3v2` on WAV/AIFF, and preserves `Cover Art` binary frames on WavPack APEv2).
- **1-Click Presets & Bilingual Fluent Dark UI (EN / FR)**:
  - Instant preset chips: **`FLAC L5`**, **`FLAC Uncompressed`**, **`WAV 24-bit`**, **`MP3 320`**, **`M4A 256`**, **`Opus 192`**.
  - Optional *Skip files already in target format*, *Delete source after conversion* (never persisted for safety), Windows completion notifications, optional auto-close on success, and JSON **Export / Import** for settings (`zconv-settings.json`).

---

## Supported Audio Formats

### Output Formats (9)

| Format | Type | Quality & Options |
| :--- | :--- | :--- |
| **FLAC** | Lossless | `Level 0` (fastest) → `Level 8` (highest) + **`Uncompressed`**, optional `16`/`24-bit` & sample rate |
| **WAV** | Lossless | `As Source`, `16-bit PCM`, `24-bit PCM`, `32-bit Float` + optional sample rate |
| **MP3 (LAME)** | Lossy | `CBR 320 / 256 / 192 / 128 kbps`, `VBR V0 / V2 / V4` (auto-clamped to `48 kHz` max) |
| **M4A (AAC)** | Lossy | `96` / `128` / `192` / `256` / `320 kbps` (faststart container) |
| **ALAC** | Lossless | Apple Lossless (`.m4a`), optional `16`/`24-bit` & sample rate |
| **AIFF** | Lossless | `As Source`, `16-bit PCM`, `24-bit PCM`, `32-bit Float` with `ID3v2` tags |
| **Ogg Vorbis** | Lossy | `Q4` (~128 kbps) → `Q10` (~500 kbps) VBR |
| **Opus** | Lossy | `64` / `96` / `128` / `192` / `256` / `320 kbps` VBR |
| **WavPack** | Lossless | `Fast` (0) / `Normal` (1) / `High` (2) / `Very High` (3) |

### Input Formats (24 Extensions)

| Category | Formats |
| :--- | :--- |
| **Lossless** | `FLAC`, `WAV`, `AIFF`, `AIF`, `AIFC`, `ALAC`, `APE`, `WV` (WavPack), `TTA`, `DSF` (DSD) |
| **Lossy** | `MP3`, `M4A`, `MP4`, `M4B`, `AAC`, `OGG`, `OGA`, `OPUS`, `SPX` (Speex), `MPC` (Musepack), `WMA` |
| **Containers** | `MKA` (Matroska Audio), `ASF`, `WEBM` |

---

## Portable Installation (Windows 11 / 10)

1. Download **`Z-Converter.v1.0.zip`** from the [Latest Release](https://github.com/x-R0b0T-x/Z-Converter/releases/latest).
2. Extract the archive anywhere — you will immediately get the **`Z-Converter`** folder with its custom gold studio icon and **`Z-Converter.exe`** inside.
3. Run **`Z-Converter.exe`** — drag & drop audio files or folders onto the window, or open **Settings (⚙)** to enable the **Windows Explorer right-click menu**.

> **CLI Explorer Controls**
> ```powershell
> .\Z-Converter.exe --install-explorer    # Register Windows 11 & classic right-click menu
> .\Z-Converter.exe --uninstall-explorer  # Cleanly remove Explorer integration
> ```

> **Windows SmartScreen Note**: Because `Z-Converter.exe` is an independent open-source build and is **not digitally code-signed**, Windows SmartScreen may show an *"Unknown publisher"* warning on first launch. Verify the SHA-256 checksum provided on the release page, then click **More info → Run anyway**.

---

## Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Shift + Right-Click → Z-Converter` | Express conversion using last format & quality (still asks on file conflicts) |
| `Enter` *(in conflict prompt)* | Confirm custom filename and rename |
| `Esc` *(in conflict prompt)* | Cancel conversion |

---

## Tech Stack & Building from Source

- **Core Engine & Metadata**: Rust (`lofty` 0.22, `rayon` 1, `walkdir` 2, `zstd` 0.13)
- **Windows Shell Extension**: Pure Rust COM DLL (`IExplorerCommand`) via `windows` / `windows-core`
- **Audio Backend**: Embedded `zstd`-compressed FFmpeg 9.1 (static Windows x64 build)
- **Desktop Shell & UI**: Tauri v2 + TypeScript + Vite (zero UI framework bloat)

**Prerequisites**: Rust (`cargo`), Node.js (v18+), and Windows 10/11 SDK.

```bash
npm install
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/prepare-ffmpeg.ps1
cargo run -p zconv-icon-gen
cargo build --release -p zconv-shell-ext -p zconv-stub
copy target\release\zconv_shell_ext.dll src-tauri\embedded\
copy target\release\zconv-stub.exe src-tauri\embedded\
cargo test --release -p zconv-core
npm run build
npx tauri build --no-bundle
```

The standalone executable is output to `target\release\z-converter.exe`.

---

## License

Licensed under the **GNU General Public License v3.0 (GPL-3.0)** — see [LICENSE](LICENSE) for details.

---

<div align="center">
  <sub>
    #ZConverter #AudioConverter #MusicConverter #FLAC #MP3 #WAV #ALAC #AAC #Opus #OggVorbis #WavPack #AIFF #LosslessAudio #BatchConverter #FFmpeg #Windows11 #ExplorerIntegration #ContextMenu #Portable #Rust #Tauri #OpenSource
  </sub>
</div>
