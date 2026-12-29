use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const EMBEDDED_FFMPEG_ZST: &[u8] = include_bytes!("../embedded/ffmpeg.exe.zst");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FfmpegInfo {
    pub path: String,
    pub version: String,
    pub source: String, // "embedded" | "custom"
    pub cpu_count: usize,
    pub ready: bool,
    pub error: Option<String>,
}

fn embedded_fingerprint() -> String {
    // Fast deterministic FNV-1a hash + length to detect binary updates
    let mut h: u64 = 0xcbf29ce484222325;
    let step = (EMBEDDED_FFMPEG_ZST.len() / 4096).max(1);
    for &b in EMBEDDED_FFMPEG_ZST.iter().step_by(step) {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("zconv-ffmpeg-{}-{:016x}", EMBEDDED_FFMPEG_ZST.len(), h)
}

fn app_bin_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Z-Converter").join("bin")
}

fn custom_ffmpeg_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let candidate = dir.join("ffmpeg.exe");
    if candidate.is_file() {
        Some(candidate)
    } else {
        None
    }
}

pub fn ensure_ffmpeg() -> Result<(PathBuf, &'static str), String> {
    if let Some(custom) = custom_ffmpeg_path() {
        return Ok((custom, "custom"));
    }

    let bin_dir = app_bin_dir();
    let ffmpeg_exe = bin_dir.join("ffmpeg.exe");
    let marker_file = bin_dir.join(".version");
    let fp = embedded_fingerprint();

    if ffmpeg_exe.is_file() {
        if let Ok(existing_fp) = fs::read_to_string(&marker_file) {
            if existing_fp.trim() == fp {
                return Ok((ffmpeg_exe, "embedded"));
            }
        }
    }

    fs::create_dir_all(&bin_dir)
        .map_err(|e| format!("Failed to create FFmpeg runtime folder: {}", e))?;

    let tmp_name = format!("ffmpeg.exe.tmp.{}", std::process::id());
    let tmp_path = bin_dir.join(tmp_name);

    {
        let mut decoder = zstd::stream::Decoder::new(Cursor::new(EMBEDDED_FFMPEG_ZST))
            .map_err(|e| format!("Failed to initialize zstd decoder: {}", e))?;
        let mut out = File::create(&tmp_path)
            .map_err(|e| format!("Failed to create temporary FFmpeg binary: {}", e))?;
        std::io::copy(&mut decoder, &mut out)
            .map_err(|e| format!("Failed to extract embedded FFmpeg: {}", e))?;
        out.flush()
            .map_err(|e| format!("Failed to flush FFmpeg binary: {}", e))?;
    }

    if ffmpeg_exe.exists() {
        let _ = fs::remove_file(&ffmpeg_exe);
    }

    if let Err(e) = fs::rename(&tmp_path, &ffmpeg_exe) {
        let _ = fs::remove_file(&tmp_path);
        // If another instance already placed ffmpeg.exe, reuse it cleanly
        if !ffmpeg_exe.is_file() {
            return Err(format!("Failed to finalize FFmpeg binary: {}", e));
        }
    }

    let _ = fs::write(&marker_file, fp.as_bytes());
    Ok((ffmpeg_exe, "embedded"))
}

fn read_ffmpeg_version(path: &Path) -> String {
    let mut cmd = Command::new(path);
    cmd.arg("-version");
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    match cmd.output() {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            text.lines()
                .next()
                .unwrap_or("FFmpeg")
                .trim()
                .to_string()
        }
        _ => "FFmpeg".to_string(),
    }
}

pub fn get_ffmpeg_info() -> FfmpegInfo {
    let cpu_count = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);

    match ensure_ffmpeg() {
        Ok((path, source)) => {
            let version = read_ffmpeg_version(&path);
            FfmpegInfo {
                path: path.to_string_lossy().to_string(),
                version,
                source: source.to_string(),
                cpu_count,
                ready: true,
                error: None,
            }
        }
        Err(e) => FfmpegInfo {
            path: String::new(),
            version: String::new(),
            source: "embedded".to_string(),
            cpu_count,
            ready: false,
            error: Some(e),
        },
    }
}
