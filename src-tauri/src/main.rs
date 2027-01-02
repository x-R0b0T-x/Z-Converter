#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ffmpeg_runtime;
mod shell_install;

use ffmpeg_runtime::FfmpegInfo;
use serde::Serialize;
use shell_install::{ExplorerIntegrationStatus, ScriptActionResult};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use zconv_core::codecs::ConversionOptions;
use zconv_core::engine::{
    find_output_conflicts, run_batch_conversion, CancellationController, OutputConflict,
};
use zconv_core::formats::expand_input_paths;
use zconv_core::probe::{probe_entry, AudioFileInfo};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize)]
struct InitialSession {
    files: Vec<AudioFileInfo>,
    quick_start: bool,
}

struct AppState {
    initial_paths: Mutex<Vec<PathBuf>>,
    frontend_ready: AtomicBool,
    quick_start: bool,
    active_cancel: Mutex<Option<Arc<CancellationController>>>,
}

#[cfg(target_os = "windows")]
fn is_shift_held() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(v_key: i32) -> i16;
    }
    unsafe { (GetAsyncKeyState(0x10) as u16 & 0x8000) != 0 }
}

#[cfg(not(target_os = "windows"))]
fn is_shift_held() -> bool {
    false
}

fn collect_cli_paths_from_args(args: &[String]) -> Vec<PathBuf> {
    let mut raw_paths: Vec<PathBuf> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--paths-file" {
            if let Some(file_arg) = args.get(i + 1) {
                let p = PathBuf::from(file_arg);
                if let Ok(content) = std::fs::read_to_string(&p) {
                    for line in content.lines() {
                        let trimmed = line.trim();
                        if !trimmed.is_empty() {
                            raw_paths.push(PathBuf::from(trimmed));
                        }
                    }
                }
                let _ = std::fs::remove_file(&p);
                i += 2;
                continue;
            }
        } else if !args[i].starts_with("--") {
            raw_paths.push(PathBuf::from(&args[i]));
        }
        i += 1;
    }
    raw_paths
}

fn collect_cli_paths() -> Vec<PathBuf> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    collect_cli_paths_from_args(&args)
}

#[tauri::command]
async fn get_initial_session(state: State<'_, AppState>) -> Result<InitialSession, String> {
    state.frontend_ready.store(true, Ordering::SeqCst);
    let paths = state
        .initial_paths
        .lock()
        .map(|mut g| std::mem::take(&mut *g))
        .unwrap_or_default();
    let quick_start = state.quick_start && !paths.is_empty();
    if paths.is_empty() {
        return Ok(InitialSession {
            files: Vec::new(),
            quick_start: false,
        });
    }
    let files = tokio::task::spawn_blocking(move || {
        expand_input_paths(&paths)
            .iter()
            .map(probe_entry)
            .collect()
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(InitialSession { files, quick_start })
}

#[tauri::command]
fn write_text_file(path: String, content: String) -> Result<(), String> {
    std::fs::write(&path, content.as_bytes()).map_err(|e| e.to_string())
}

#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn send_windows_notification(title: String, body: String) {
    std::thread::spawn(move || {
        let esc = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('\'', "''")
        };
        let t_xml = esc(&title);
        let b_xml = esc(&body);
        let ps = format!(
            r#"
$ErrorActionPreference = 'SilentlyContinue'
try {{
    [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
    [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null
    $xml = New-Object Windows.Data.Xml.Dom.XmlDocument
    $xml.LoadXml("<toast><visual><binding template='ToastGeneric'><text>{t_xml}</text><text>{b_xml}</text></binding></visual></toast>")
    $toast = New-Object Windows.UI.Notifications.ToastNotification $xml
    $appId = '{{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}}\WindowsPowerShell\v1.0\powershell.exe'
    [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($appId).Show($toast)
}} catch {{
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing | Out-Null
    $ni = New-Object System.Windows.Forms.NotifyIcon
    $ni.Icon = [System.Drawing.SystemIcons]::Information
    $ni.Visible = $true
    $ni.ShowBalloonTip(4000, '{t_xml}', '{b_xml}', [System.Windows.Forms.ToolTipIcon]::Info)
    Start-Sleep -Milliseconds 4200
    $ni.Dispose()
}}
"#
        );
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps]);
        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.status();
    });
}

#[tauri::command]
async fn get_initial_files(state: State<'_, AppState>) -> Result<Vec<AudioFileInfo>, String> {
    let paths = state
        .initial_paths
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    tokio::task::spawn_blocking(move || {
        expand_input_paths(&paths)
            .iter()
            .map(probe_entry)
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn add_paths(paths: Vec<String>) -> Result<Vec<AudioFileInfo>, String> {
    let raw: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    tokio::task::spawn_blocking(move || {
        expand_input_paths(&raw)
            .iter()
            .map(probe_entry)
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_ffmpeg_info() -> Result<FfmpegInfo, String> {
    tokio::task::spawn_blocking(ffmpeg_runtime::get_ffmpeg_info)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn check_output_conflicts(
    files: Vec<AudioFileInfo>,
    options: ConversionOptions,
) -> Result<Vec<OutputConflict>, String> {
    find_output_conflicts(&files, &options)
}

#[tauri::command]
async fn start_conversion(
    app: AppHandle,
    state: State<'_, AppState>,
    files: Vec<AudioFileInfo>,
    options: ConversionOptions,
) -> Result<(), String> {
    if files.is_empty() {
        return Err("No files selected".into());
    }

    // Cancel any stale job just in case
    {
        if let Ok(mut guard) = state.active_cancel.lock() {
            if let Some(prev) = guard.take() {
                prev.cancel_all();
            }
        }
    }

    let cancel = CancellationController::new();
    {
        if let Ok(mut guard) = state.active_cancel.lock() {
            *guard = Some(cancel.clone());
        }
    }

    let app_handle = app.clone();
    tokio::task::spawn_blocking(move || {
        let ffmpeg_res = ffmpeg_runtime::ensure_ffmpeg();
        let ffmpeg_path = match ffmpeg_res {
            Ok((p, _)) => p,
            Err(e) => {
                let _ = app_handle.emit(
                    "zconv-done",
                    zconv_core::engine::ConversionSummary {
                        total: files.len(),
                        succeeded: 0,
                        skipped: 0,
                        failed: files.len(),
                        cancelled: false,
                        total_input_bytes: 0,
                        total_output_bytes: 0,
                        elapsed_secs: 0.0,
                        last_output_dir: None,
                    },
                );
                let _ = app_handle.emit("zconv-error", e);
                return;
            }
        };

        let summary = run_batch_conversion(&ffmpeg_path, &files, &options, cancel, |evt| {
            let _ = app_handle.emit("zconv-progress", &evt);
        });

        let state_ref = app_handle.state::<AppState>();
        if let Ok(mut guard) = state_ref.active_cancel.lock() {
            *guard = None;
        }

        let _ = app_handle.emit("zconv-done", &summary);
    });

    Ok(())
}

#[tauri::command]
fn cancel_conversion(state: State<'_, AppState>) {
    if let Ok(guard) = state.active_cancel.lock() {
        if let Some(ctrl) = guard.as_ref() {
            ctrl.cancel_all();
        }
    }
}

#[tauri::command]
fn open_folder_in_explorer(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    let target = if p.is_file() {
        p.parent().map(|d| d.to_path_buf()).unwrap_or(p)
    } else {
        p
    };
    if !target.exists() {
        return Err("Folder does not exist".into());
    }
    Command::new("explorer.exe")
        .arg(&target)
        .spawn()
        .map_err(|e| format!("Failed to open Explorer: {}", e))?;
    Ok(())
}

#[tauri::command]
fn get_explorer_integration_status() -> ExplorerIntegrationStatus {
    shell_install::get_status()
}

#[tauri::command]
fn install_explorer_integration() -> ScriptActionResult {
    shell_install::install()
}

#[tauri::command]
fn uninstall_explorer_integration() -> ScriptActionResult {
    shell_install::uninstall()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--install-explorer") {
        let res = shell_install::install();
        if !res.ok {
            eprintln!("{}", res.output);
            std::process::exit(1);
        }
        return;
    }
    if args.iter().any(|a| a == "--uninstall-explorer") {
        let res = shell_install::uninstall();
        if !res.ok {
            eprintln!("{}", res.output);
            std::process::exit(1);
        }
        return;
    }

    let initial = collect_cli_paths();
    let quick_start = !initial.is_empty() && (args.iter().any(|a| a == "--quick") || is_shift_held());

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            let incoming = if argv.len() > 1 {
                collect_cli_paths_from_args(&argv[1..])
            } else {
                Vec::new()
            };

            if let Some(win) = app.get_webview_window("main") {
                let _ = win.unminimize();
                let _ = win.show();
                let _ = win.set_focus();
            }

            if incoming.is_empty() {
                return;
            }

            let state = app.state::<AppState>();
            if !state.frontend_ready.load(Ordering::SeqCst) {
                if let Ok(mut guard) = state.initial_paths.lock() {
                    for p in incoming {
                        if !guard.contains(&p) {
                            guard.push(p);
                        }
                    }
                }
                return;
            }

            let app_handle = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let probed: Vec<AudioFileInfo> = expand_input_paths(&incoming)
                    .iter()
                    .map(probe_entry)
                    .collect();
                if !probed.is_empty() {
                    let _ = app_handle.emit("zconv-add-files", &probed);
                }
            });
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            initial_paths: Mutex::new(initial),
            frontend_ready: AtomicBool::new(false),
            quick_start,
            active_cancel: Mutex::new(None),
        })
        .setup(|app| {
            if let Some(win) = app.get_webview_window("main") {
                #[cfg(target_os = "windows")]
                {
                    let _ = window_vibrancy::apply_mica(&win, Some(true));
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_initial_session,
            get_initial_files,
            add_paths,
            get_ffmpeg_info,
            check_output_conflicts,
            start_conversion,
            cancel_conversion,
            open_folder_in_explorer,
            write_text_file,
            read_text_file,
            send_windows_notification,
            get_explorer_integration_status,
            install_explorer_integration,
            uninstall_explorer_integration,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Z-Converter");
}
