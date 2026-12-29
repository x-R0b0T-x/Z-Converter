use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const SHELL_DLL: &[u8] = include_bytes!("../embedded/zconv_shell_ext.dll");
const STUB_EXE: &[u8] = include_bytes!("../embedded/zconv-stub.exe");
const APPX_MANIFEST: &[u8] = include_bytes!("../../packaging/sparse-msix/AppxManifest.xml");
const STORE_LOGO: &[u8] = include_bytes!("../../packaging/sparse-msix/Assets/StoreLogo.png");
const SQ44_LOGO: &[u8] = include_bytes!("../../packaging/sparse-msix/Assets/Square44x44Logo.png");
const SQ150_LOGO: &[u8] = include_bytes!("../../packaging/sparse-msix/Assets/Square150x150Logo.png");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExplorerIntegrationStatus {
    pub classic_menu_installed: bool,
    pub win11_sparse_msix_installed: bool,
    pub dll_present: bool,
    pub manifest_present: bool,
    pub app_dir: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptActionResult {
    pub ok: bool,
    pub output: String,
}

pub fn shell_support_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Z-Converter").join("shell")
}

fn current_exe_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("Z-Converter.exe"))
}

fn run_ps(script: &str) -> ScriptActionResult {
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    match cmd.output() {
        Ok(o) => ScriptActionResult {
            ok: o.status.success(),
            output: format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            )
            .trim()
            .to_string(),
        },
        Err(e) => ScriptActionResult {
            ok: false,
            output: e.to_string(),
        },
    }
}

fn ps_quote(path: &Path) -> String {
    path.to_string_lossy().replace('\'', "''")
}

pub fn get_status() -> ExplorerIntegrationStatus {
    let shell_dir = shell_support_dir();
    let dll_present = shell_dir.join("zconv_shell_ext.dll").exists();
    let manifest_present = shell_dir.join("AppxManifest.xml").exists();

    let ps = r#"
$classic = Test-Path 'HKCU:\Software\Classes\Directory\shell\ZConverter'
$msix = $null -ne (Get-AppxPackage -Name 'ZConverter.ShellExt' -ErrorAction SilentlyContinue)
Write-Output "$classic|$msix"
"#;
    let res = run_ps(ps);
    let (classic, msix, message) = if res.ok {
        let parts: Vec<&str> = res.output.lines().last().unwrap_or("").split('|').collect();
        (
            parts.first().copied().unwrap_or("") == "True",
            parts.get(1).copied().unwrap_or("") == "True",
            String::new(),
        )
    } else {
        (false, false, res.output)
    };

    ExplorerIntegrationStatus {
        classic_menu_installed: classic,
        win11_sparse_msix_installed: msix,
        dll_present,
        manifest_present,
        app_dir: shell_dir.to_string_lossy().to_string(),
        message,
    }
}

pub fn install() -> ScriptActionResult {
    let shell_dir = shell_support_dir();
    let assets_dir = shell_dir.join("Assets");
    let exe_path = current_exe_path();

    if let Err(e) = std::fs::create_dir_all(&assets_dir) {
        return ScriptActionResult {
            ok: false,
            output: format!("Failed to create shell folder: {}", e),
        };
    }

    let write_pair = [
        (shell_dir.join("zconv_shell_ext.dll"), SHELL_DLL),
        (shell_dir.join("zconv-stub.exe"), STUB_EXE),
        (shell_dir.join("AppxManifest.xml"), APPX_MANIFEST),
        (assets_dir.join("StoreLogo.png"), STORE_LOGO),
        (assets_dir.join("Square44x44Logo.png"), SQ44_LOGO),
        (assets_dir.join("Square150x150Logo.png"), SQ150_LOGO),
    ];

    for (dest, bytes) in write_pair {
        if let Err(e) = std::fs::write(&dest, bytes) {
            if !dest.exists() {
                return ScriptActionResult {
                    ok: false,
                    output: format!("Failed to write {}: {}", dest.display(), e),
                };
            }
        }
    }

    if let Err(e) = std::fs::write(
        shell_dir.join("zconv_exe_path.txt"),
        exe_path.to_string_lossy().as_bytes(),
    ) {
        return ScriptActionResult {
            ok: false,
            output: format!("Failed to write zconv_exe_path.txt: {}", e),
        };
    }

    let dir_q = ps_quote(&shell_dir);
    let exe_q = ps_quote(&exe_path);
    let dll_q = ps_quote(&shell_dir.join("zconv_shell_ext.dll"));
    let manifest_q = ps_quote(&shell_dir.join("AppxManifest.xml"));

    let ps = format!(
        r#"
$ErrorActionPreference = 'Stop'
$Dir = '{dir_q}'
$Exe = '{exe_q}'
$Dll = '{dll_q}'
$Manifest = '{manifest_q}'

$ClsidCmd = '{{C9F42A10-7E3B-4D9C-8B12-6A4D9E3C2001}}'
$Exts = @(
    'flac','mp3','wav','aiff','aif','aifc','m4a','mp4','m4b','aac','alac',
    'ogg','oga','opus','spx','ape','wv','mpc','dsf','tta','mka','wma','asf','webm'
)

New-Item -Path "HKCU:\Software\Classes\CLSID\$ClsidCmd\InprocServer32" -Force | Out-Null
Set-ItemProperty -Path "HKCU:\Software\Classes\CLSID\$ClsidCmd" -Name '(default)' -Value 'Z-Converter Explorer Command'
Set-ItemProperty -Path "HKCU:\Software\Classes\CLSID\$ClsidCmd\InprocServer32" -Name '(default)' -Value $Dll
Set-ItemProperty -Path "HKCU:\Software\Classes\CLSID\$ClsidCmd\InprocServer32" -Name 'ThreadingModel' -Value 'Apartment'

foreach ($ext in $Exts) {{
    $base = "HKCU:\Software\Classes\SystemFileAssociations\.$ext"
    New-Item -Path "$base\shell\ZConverter\command" -Force | Out-Null
    Set-ItemProperty -Path "$base\shell\ZConverter" -Name '(default)' -Value 'Z-Converter'
    Set-ItemProperty -Path "$base\shell\ZConverter" -Name 'Icon' -Value "$Exe,0"
    Set-ItemProperty -Path "$base\shell\ZConverter\command" -Name '(default)' -Value "`"$Exe`" `"%1`""
}}

New-Item -Path 'HKCU:\Software\Classes\Directory\shell\ZConverter\command' -Force | Out-Null
Set-ItemProperty -Path 'HKCU:\Software\Classes\Directory\shell\ZConverter' -Name '(default)' -Value 'Z-Converter'
Set-ItemProperty -Path 'HKCU:\Software\Classes\Directory\shell\ZConverter' -Name 'Icon' -Value "$Exe,0"
Set-ItemProperty -Path 'HKCU:\Software\Classes\Directory\shell\ZConverter\command' -Name '(default)' -Value "`"$Exe`" `"%1`""

try {{
    $existing = Get-AppxPackage -Name 'ZConverter.ShellExt' -ErrorAction SilentlyContinue
    if ($existing) {{
        Remove-AppxPackage -Package $existing.PackageFullName -ErrorAction SilentlyContinue
    }}
    Add-AppxPackage -Register $Manifest -ExternalLocation $Dir
    Write-Output 'Windows 11 Explorer integration installed.'
}} catch {{
    Write-Output "Classic menu installed (MSIX note: $($_.Exception.Message))."
}}
"#
    );

    run_ps(&ps)
}

pub fn uninstall() -> ScriptActionResult {
    let shell_dir = shell_support_dir();
    let shell_q = ps_quote(&shell_dir);

    let ps = format!(
        r#"
$ErrorActionPreference = 'SilentlyContinue'
$ClsidCmd = '{{C9F42A10-7E3B-4D9C-8B12-6A4D9E3C2001}}'
$Exts = @(
    'flac','mp3','wav','aiff','aif','aifc','m4a','mp4','m4b','aac','alac',
    'ogg','oga','opus','spx','ape','wv','mpc','dsf','tta','mka','wma','asf','webm'
)

$pkg = Get-AppxPackage -Name 'ZConverter.ShellExt' -ErrorAction SilentlyContinue
if ($pkg) {{
    Remove-AppxPackage -Package $pkg.PackageFullName -ErrorAction SilentlyContinue
}}

foreach ($ext in $Exts) {{
    $base = "HKCU:\Software\Classes\SystemFileAssociations\.$ext"
    Remove-Item -Path "$base\shell\ZConverter" -Recurse -Force -ErrorAction SilentlyContinue
}}

Remove-Item -Path 'HKCU:\Software\Classes\Directory\shell\ZConverter' -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item -Path "HKCU:\Software\Classes\CLSID\$ClsidCmd" -Recurse -Force -ErrorAction SilentlyContinue

if (Test-Path '{shell_q}') {{
    Remove-Item -Path '{shell_q}' -Recurse -Force -ErrorAction SilentlyContinue
}}
Write-Output 'Z-Converter Explorer integration removed.'
"#
    );

    run_ps(&ps)
}
