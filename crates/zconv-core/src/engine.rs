use crate::codecs::{build_ffmpeg_args, ConflictPolicy, ConversionOptions, OutputMode};
use crate::formats::canonical_key;
use crate::metadata::copy_tags_and_cover;
use crate::probe::AudioFileInfo;
use rayon::ThreadPoolBuilder;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileJobStatus {
    Queued,
    Converting,
    Done,
    Skipped,
    Error,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressEvent {
    pub index: usize,
    pub total: usize,
    pub path: String,
    pub output_path: Option<String>,
    pub status: FileJobStatus,
    pub progress: f32,
    pub speed: String,
    pub input_size: u64,
    pub output_size: Option<u64>,
    pub message: Option<String>,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversionSummary {
    pub total: usize,
    pub succeeded: usize,
    pub skipped: usize,
    pub failed: usize,
    pub cancelled: bool,
    pub total_input_bytes: u64,
    pub total_output_bytes: u64,
    pub elapsed_secs: f64,
    pub last_output_dir: Option<String>,
}

#[derive(Default)]
pub struct CancellationController {
    cancelled: AtomicBool,
    active_children: Mutex<HashMap<usize, u32>>,
}

impl CancellationController {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            cancelled: AtomicBool::new(false),
            active_children: Mutex::new(HashMap::new()),
        })
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    pub fn register_child(&self, idx: usize, pid: u32) {
        if let Ok(mut map) = self.active_children.lock() {
            map.insert(idx, pid);
        }
    }

    pub fn unregister_child(&self, idx: usize) {
        if let Ok(mut map) = self.active_children.lock() {
            map.remove(&idx);
        }
    }

    pub fn cancel_all(&self) {
        self.cancelled.store(true, Ordering::Release);
        if let Ok(map) = self.active_children.lock() {
            for &pid in map.values() {
                kill_pid(pid);
            }
        }
    }
}

fn kill_pid(pid: u32) {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("taskkill");
        cmd.args(["/F", "/T", "/PID", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.status();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputConflict {
    pub source_path: String,
    pub target_path: String,
    pub file_name: String,
    pub suggested_stem: String,
    pub suggested_file_name: String,
    pub existing_size_bytes: u64,
    pub is_same_as_source: bool,
}

fn sanitize_file_stem(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn resolve_output_path(info: &AudioFileInfo, opts: &ConversionOptions) -> Result<PathBuf, String> {
    let src_path = PathBuf::from(&info.path);
    let default_stem = src_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".into());
    let stem = match opts.custom_stem_overrides.get(&info.path) {
        Some(custom) if !custom.trim().is_empty() => sanitize_file_stem(custom, &default_stem),
        _ => default_stem,
    };
    let ext = opts.format.extension();

    let base_dir = match opts.output_mode {
        OutputMode::SameFolder => src_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".")),
        OutputMode::Subfolder => {
            let sub = sanitize_subfolder_name(&opts.subfolder_name, opts.format.default_subfolder());
            src_path
                .parent()
                .map(|p| p.join(&sub))
                .unwrap_or_else(|| PathBuf::from(&sub))
        }
        OutputMode::CustomFolder => {
            let trimmed = opts.custom_folder.trim();
            if trimmed.is_empty() {
                return Err("Custom output folder is empty".into());
            }
            let mut dir = PathBuf::from(trimmed);
            if opts.preserve_structure && !info.relative_dir.is_empty() {
                dir = dir.join(&info.relative_dir);
            }
            dir
        }
    };

    let candidate = base_dir.join(format!("{}.{}", stem, ext));
    Ok(candidate)
}

fn sanitize_subfolder_name(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .trim()
        .trim_matches(|c| c == '\\' || c == '/')
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        .collect();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

fn make_unique_path(path: &Path) -> PathBuf {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".into());
    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();

    for i in 1..10_000 {
        let name = if ext.is_empty() {
            format!("{} ({})", stem, i)
        } else {
            format!("{} ({}).{}", stem, i, ext)
        };
        let p = parent.join(name);
        if !p.exists() {
            return p;
        }
    }
    path.to_path_buf()
}

pub fn find_output_conflicts(
    files: &[AudioFileInfo],
    opts: &ConversionOptions,
) -> Result<Vec<OutputConflict>, String> {
    let mut conflicts = Vec::new();
    for info in files {
        if opts.skip_same_format && opts.format.matches_source_extension(&info.extension) {
            continue;
        }
        let src_path = PathBuf::from(&info.path);
        let target_path = resolve_output_path(info, opts)?;
        if target_path.exists() {
            let file_name = target_path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let unique = make_unique_path(&target_path);
            let suggested_stem = unique
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let suggested_file_name = unique
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let existing_size_bytes = std::fs::metadata(&target_path).map(|m| m.len()).unwrap_or(0);
            let is_same_as_source = canonical_key(&target_path) == canonical_key(&src_path);
            conflicts.push(OutputConflict {
                source_path: info.path.clone(),
                target_path: target_path.to_string_lossy().to_string(),
                file_name,
                suggested_stem,
                suggested_file_name,
                existing_size_bytes,
                is_same_as_source,
            });
        }
    }
    Ok(conflicts)
}

#[cfg(target_os = "windows")]
fn atomic_replace_file(temp_path: &Path, target_path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    const MOVEFILE_REPLACE_EXISTING: u32 = 0x0000_0001;
    const MOVEFILE_COPY_ALLOWED: u32 = 0x0000_0002;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x0000_0008;

    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
    }

    let src_w: Vec<u16> = temp_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let dst_w: Vec<u16> = target_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let flags = MOVEFILE_REPLACE_EXISTING | MOVEFILE_COPY_ALLOWED | MOVEFILE_WRITE_THROUGH;
    let backoffs = [80u64, 160, 320];

    let mut last_err = std::io::Error::last_os_error();
    for attempt in 0..=backoffs.len() {
        let ok = unsafe { MoveFileExW(src_w.as_ptr(), dst_w.as_ptr(), flags) };
        if ok != 0 {
            return Ok(());
        }
        last_err = std::io::Error::last_os_error();
        if let Some(&ms) = backoffs.get(attempt) {
            std::thread::sleep(std::time::Duration::from_millis(ms));
        }
    }
    Err(format!("MoveFileExW failed: {}", last_err))
}

#[cfg(not(target_os = "windows"))]
fn atomic_replace_file(temp_path: &Path, target_path: &Path) -> Result<(), String> {
    std::fs::rename(temp_path, target_path).map_err(|e| format!("rename failed: {}", e))
}

pub fn run_batch_conversion<F>(
    ffmpeg_path: &Path,
    files: &[AudioFileInfo],
    opts: &ConversionOptions,
    cancel: Arc<CancellationController>,
    on_progress: F,
) -> ConversionSummary
where
    F: Fn(ProgressEvent) + Sync + Send,
{
    let start = Instant::now();
    let total = files.len();

    let succeeded = AtomicUsize::new(0);
    let skipped = AtomicUsize::new(0);
    let failed = AtomicUsize::new(0);
    let total_in = Mutex::new(0u64);
    let total_out = Mutex::new(0u64);
    let last_out_dir: Mutex<Option<String>> = Mutex::new(None);
    // Track claimed output paths so parallel auto-rename never collides
    let reserved_paths: Mutex<std::collections::HashSet<String>> = Mutex::new(std::collections::HashSet::new());

    let cpu_cap = if opts.is_disk_heavy() { 4 } else { 16 };
    let default_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(cpu_cap);
    let threads = if opts.max_threads == 0 {
        default_threads
    } else {
        opts.max_threads.clamp(1, 32)
    };

    let pool = ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .unwrap_or_else(|_| ThreadPoolBuilder::new().num_threads(1).build().unwrap());

    pool.install(|| {
        use rayon::prelude::*;
        files.par_iter().enumerate().for_each(|(idx, info)| {
            if cancel.is_cancelled() {
                on_progress(ProgressEvent {
                    index: idx,
                    total,
                    path: info.path.clone(),
                    output_path: None,
                    status: FileJobStatus::Cancelled,
                    progress: 0.0,
                    speed: String::new(),
                    input_size: info.size_bytes,
                    output_size: None,
                    message: Some("Cancelled".into()),
                    warning: None,
                });
                return;
            }

            if opts.skip_same_format && opts.format.matches_source_extension(&info.extension) {
                skipped.fetch_add(1, Ordering::Relaxed);
                on_progress(ProgressEvent {
                    index: idx,
                    total,
                    path: info.path.clone(),
                    output_path: None,
                    status: FileJobStatus::Skipped,
                    progress: 1.0,
                    speed: String::new(),
                    input_size: info.size_bytes,
                    output_size: None,
                    message: Some("Skipped (already in target format)".into()),
                    warning: None,
                });
                return;
            }

            let src_path = PathBuf::from(&info.path);
            let mut target_path = match resolve_output_path(info, opts) {
                Ok(p) => p,
                Err(e) => {
                    failed.fetch_add(1, Ordering::Relaxed);
                    on_progress(ProgressEvent {
                        index: idx,
                        total,
                        path: info.path.clone(),
                        output_path: None,
                        status: FileJobStatus::Error,
                        progress: 0.0,
                        speed: String::new(),
                        input_size: info.size_bytes,
                        output_size: None,
                        message: Some(e),
                        warning: None,
                    });
                    return;
                }
            };

            let src_canon = canonical_key(&src_path);
            let is_same_file = target_path.exists() && canonical_key(&target_path) == src_canon;

            // Reserve / resolve conflicts
            {
                let mut reserved = reserved_paths.lock().unwrap();
                let mut key = target_path.to_string_lossy().to_ascii_lowercase();
                let exists_or_reserved = target_path.exists() || reserved.contains(&key);

                if exists_or_reserved {
                    match opts.conflict_policy {
                        ConflictPolicy::Skip => {
                            if !is_same_file || target_path.exists() {
                                skipped.fetch_add(1, Ordering::Relaxed);
                                on_progress(ProgressEvent {
                                    index: idx,
                                    total,
                                    path: info.path.clone(),
                                    output_path: Some(target_path.to_string_lossy().to_string()),
                                    status: FileJobStatus::Skipped,
                                    progress: 1.0,
                                    speed: String::new(),
                                    input_size: info.size_bytes,
                                    output_size: None,
                                    message: Some("Skipped (exists)".into()),
                                    warning: None,
                                });
                                return;
                            }
                        }
                        ConflictPolicy::AutoRename => {
                            let mut candidate = make_unique_path(&target_path);
                            while reserved.contains(&candidate.to_string_lossy().to_ascii_lowercase()) {
                                let parent = candidate.parent().unwrap_or_else(|| Path::new("."));
                                let stem = candidate
                                    .file_stem()
                                    .map(|s| s.to_string_lossy().to_string())
                                    .unwrap_or_default();
                                let ext = opts.format.extension();
                                candidate = parent.join(format!("{}_1.{}", stem, ext));
                            }
                            target_path = candidate;
                            key = target_path.to_string_lossy().to_ascii_lowercase();
                        }
                        ConflictPolicy::Overwrite => {}
                    }
                }
                reserved.insert(key);
            }

            if let Some(parent) = target_path.parent() {
                if let Err(e) = std::fs::create_dir_all(parent) {
                    failed.fetch_add(1, Ordering::Relaxed);
                    on_progress(ProgressEvent {
                        index: idx,
                        total,
                        path: info.path.clone(),
                        output_path: Some(target_path.to_string_lossy().to_string()),
                        status: FileJobStatus::Error,
                        progress: 0.0,
                        speed: String::new(),
                        input_size: info.size_bytes,
                        output_size: None,
                        message: Some(format!("Cannot create output folder: {}", e)),
                        warning: None,
                    });
                    return;
                }
            }

            // Encode to sibling temp file so in-place re-encodes and errors never destroy files
            let pid = std::process::id();
            let temp_name = format!(
                ".zconv_tmp_{}_{}.{}",
                pid,
                idx,
                opts.format.extension()
            );
            let temp_path = target_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(temp_name);

            let args = build_ffmpeg_args(&src_path, &temp_path, info, opts);

            on_progress(ProgressEvent {
                index: idx,
                total,
                path: info.path.clone(),
                output_path: Some(target_path.to_string_lossy().to_string()),
                status: FileJobStatus::Converting,
                progress: 0.0,
                speed: String::new(),
                input_size: info.size_bytes,
                output_size: None,
                message: None,
                warning: None,
            });

            let mut cmd = Command::new(ffmpeg_path);
            cmd.args(&args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            #[cfg(target_os = "windows")]
            cmd.creation_flags(CREATE_NO_WINDOW);

            let mut child: Child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    failed.fetch_add(1, Ordering::Relaxed);
                    on_progress(ProgressEvent {
                        index: idx,
                        total,
                        path: info.path.clone(),
                        output_path: None,
                        status: FileJobStatus::Error,
                        progress: 0.0,
                        speed: String::new(),
                        input_size: info.size_bytes,
                        output_size: None,
                        message: Some(format!("Failed to start FFmpeg: {}", e)),
                        warning: None,
                    });
                    return;
                }
            };

            let child_pid = child.id();
            cancel.register_child(idx, child_pid);

            let stderr_handle = child.stderr.take().map(|err| {
                std::thread::spawn(move || {
                    let mut s = String::new();
                    let _ = std::io::Read::read_to_string(&mut BufReader::new(err), &mut s);
                    s
                })
            });

            let duration_us = (info.duration_secs * 1_000_000.0).max(1.0);
            let mut last_speed = String::new();
            let mut last_emit = Instant::now();

            if let Some(stdout) = child.stdout.take() {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    if let Some(val) = line.strip_prefix("speed=") {
                        let s = val.trim();
                        if !s.is_empty() && s != "N/A" {
                            last_speed = s.to_string();
                        }
                    } else if let Some(val) = line
                        .strip_prefix("out_time_us=")
                        .or_else(|| line.strip_prefix("out_time_ms="))
                    {
                        if let Ok(us) = val.trim().parse::<f64>() {
                            let pct = if info.duration_secs > 0.0 {
                                (us / duration_us).clamp(0.0, 0.99) as f32
                            } else {
                                0.5
                            };
                            if last_emit.elapsed().as_millis() >= 90 {
                                last_emit = Instant::now();
                                on_progress(ProgressEvent {
                                    index: idx,
                                    total,
                                    path: info.path.clone(),
                                    output_path: Some(target_path.to_string_lossy().to_string()),
                                    status: FileJobStatus::Converting,
                                    progress: pct,
                                    speed: last_speed.clone(),
                                    input_size: info.size_bytes,
                                    output_size: None,
                                    message: None,
                                    warning: None,
                                });
                            }
                        }
                    }
                }
            }

            let status = child.wait();
            cancel.unregister_child(idx);
            let stderr_text = stderr_handle
                .and_then(|h| h.join().ok())
                .unwrap_or_default()
                .trim()
                .to_string();

            if cancel.is_cancelled() {
                let _ = std::fs::remove_file(&temp_path);
                on_progress(ProgressEvent {
                    index: idx,
                    total,
                    path: info.path.clone(),
                    output_path: None,
                    status: FileJobStatus::Cancelled,
                    progress: 0.0,
                    speed: String::new(),
                    input_size: info.size_bytes,
                    output_size: None,
                    message: Some("Cancelled".into()),
                    warning: None,
                });
                return;
            }

            let exit_ok = status.map(|s| s.success()).unwrap_or(false);
            let temp_size = std::fs::metadata(&temp_path).map(|m| m.len()).unwrap_or(0);

            if !exit_ok || temp_size == 0 {
                let _ = std::fs::remove_file(&temp_path);
                failed.fetch_add(1, Ordering::Relaxed);
                let msg = if !stderr_text.is_empty() {
                    stderr_text
                } else {
                    "FFmpeg encoding failed".into()
                };
                on_progress(ProgressEvent {
                    index: idx,
                    total,
                    path: info.path.clone(),
                    output_path: None,
                    status: FileJobStatus::Error,
                    progress: 0.0,
                    speed: String::new(),
                    input_size: info.size_bytes,
                    output_size: None,
                    message: Some(msg),
                    warning: None,
                });
                return;
            }

            let mut warning = None;
            if opts.preserve_metadata {
                if let Err(e) = copy_tags_and_cover(&src_path, &temp_path) {
                    warning = Some(e);
                }
            }

            // Atomic replacement via MoveFileExW with retries — never erases destination on failure
            if let Err(e) = atomic_replace_file(&temp_path, &target_path) {
                let _ = std::fs::remove_file(&temp_path);
                failed.fetch_add(1, Ordering::Relaxed);
                on_progress(ProgressEvent {
                    index: idx,
                    total,
                    path: info.path.clone(),
                    output_path: Some(target_path.to_string_lossy().to_string()),
                    status: FileJobStatus::Error,
                    progress: 0.0,
                    speed: String::new(),
                    input_size: info.size_bytes,
                    output_size: None,
                    message: Some(format!("Failed to finalize output: {}", e)),
                    warning,
                });
                return;
            }

            let final_size = std::fs::metadata(&target_path)
                .map(|m| m.len())
                .unwrap_or(temp_size);

            // Only delete source if requested AND destination is a different file
            let final_canon = canonical_key(&target_path);
            if opts.delete_source && final_canon != src_canon {
                let _ = std::fs::remove_file(&src_path);
            }

            if let Some(parent) = target_path.parent() {
                if let Ok(mut g) = last_out_dir.lock() {
                    *g = Some(parent.to_string_lossy().to_string());
                }
            }
            if let Ok(mut ti) = total_in.lock() {
                *ti += info.size_bytes;
            }
            if let Ok(mut to) = total_out.lock() {
                *to += final_size;
            }

            succeeded.fetch_add(1, Ordering::Relaxed);
            on_progress(ProgressEvent {
                index: idx,
                total,
                path: info.path.clone(),
                output_path: Some(target_path.to_string_lossy().to_string()),
                status: FileJobStatus::Done,
                progress: 1.0,
                speed: last_speed,
                input_size: info.size_bytes,
                output_size: Some(final_size),
                message: None,
                warning,
            });
        });
    });

    let total_input_bytes = *total_in.lock().unwrap();
    let total_output_bytes = *total_out.lock().unwrap();
    let last_output_dir = last_out_dir.lock().unwrap().clone();

    ConversionSummary {
        total,
        succeeded: succeeded.load(Ordering::Relaxed),
        skipped: skipped.load(Ordering::Relaxed),
        failed: failed.load(Ordering::Relaxed),
        cancelled: cancel.is_cancelled(),
        total_input_bytes,
        total_output_bytes,
        elapsed_secs: start.elapsed().as_secs_f64(),
        last_output_dir,
    }
}
