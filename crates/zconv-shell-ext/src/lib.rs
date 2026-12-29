#![allow(non_snake_case)]

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};

use windows::core::{
    implement, Error, Interface, Result, GUID, HRESULT, PCWSTR, PWSTR,
};
use windows::Win32::Foundation::{
    BOOL, CLASS_E_CLASSNOTAVAILABLE, E_FAIL, E_NOTIMPL, E_POINTER, HMODULE, MAX_PATH, S_FALSE, S_OK,
};
use windows::Win32::System::Com::{
    CoTaskMemAlloc, IBindCtx, IClassFactory, IClassFactory_Impl,
};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows::Win32::System::Threading::{
    CreateProcessW, CREATE_NO_WINDOW, PROCESS_INFORMATION, STARTUPINFOW,
};
use windows::Win32::UI::Shell::{
    IEnumExplorerCommand, IExplorerCommand, IExplorerCommand_Impl, IShellItemArray,
    ECF_DEFAULT, ECS_ENABLED, ECS_HIDDEN, SIGDN_FILESYSPATH,
};

/// {C9F42A10-7E3B-4D9C-8B12-6A4D9E3C2001}
pub const CLSID_ZCONV_EXPLORER_COMMAND: GUID =
    GUID::from_u128(0xc9f42a10_7e3b_4d9c_8b12_6a4d9e3c2001);

static MODULE_HANDLE: AtomicIsize = AtomicIsize::new(0);
static DLL_REF_COUNT: AtomicU32 = AtomicU32::new(0);

fn alloc_co_pwstr(s: &str) -> Result<PWSTR> {
    let wide: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        let ptr = CoTaskMemAlloc(byte_len) as *mut u16;
        if ptr.is_null() {
            return Err(Error::from_hresult(E_POINTER));
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        Ok(PWSTR(ptr))
    }
}

fn get_module_dir() -> Option<PathBuf> {
    let raw = MODULE_HANDLE.load(Ordering::Acquire);
    if raw == 0 {
        return None;
    }
    let hmod = HMODULE(raw as *mut c_void);
    let mut buf = vec![0u16; MAX_PATH as usize];
    let len = unsafe { GetModuleFileNameW(hmod, &mut buf) } as usize;
    if len == 0 {
        return None;
    }
    let path_str = String::from_utf16_lossy(&buf[..len]);
    PathBuf::from(path_str).parent().map(|p| p.to_path_buf())
}

fn extract_paths(psiitemarray: Option<&IShellItemArray>) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let Some(arr) = psiitemarray else {
        return paths;
    };
    let count = unsafe { arr.GetCount().unwrap_or(0) };
    for i in 0..count {
        if let Ok(item) = unsafe { arr.GetItemAt(i) } {
            if let Ok(pwstr) = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) } {
                let s = unsafe { pwstr.to_string().unwrap_or_default() };
                unsafe {
                    windows::Win32::System::Com::CoTaskMemFree(Some(pwstr.0 as *const c_void));
                }
                if !s.is_empty() {
                    paths.push(PathBuf::from(s));
                }
            }
        }
    }
    paths
}

fn resolve_zconv_exe() -> Option<PathBuf> {
    let dir = get_module_dir()?;
    if let Ok(raw) = std::fs::read_to_string(dir.join("zconv_exe_path.txt")) {
        let p = PathBuf::from(raw.trim());
        if p.exists() {
            return Some(p);
        }
    }
    for name in ["Z-Converter.exe", "z-converter.exe"] {
        let candidate = dir.join(name);
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(v_key: i32) -> i16;
}

fn is_shift_pressed() -> bool {
    // VK_SHIFT = 0x10; MSB set while key is held down
    unsafe { (GetAsyncKeyState(0x10) as u16 & 0x8000) != 0 }
}

fn launch_zconv_with_paths(paths: &[PathBuf]) -> Result<()> {
    let exe = resolve_zconv_exe().ok_or_else(|| Error::from_hresult(E_FAIL))?;

    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_file = std::env::temp_dir().join(format!("zconv_launch_{}_{}.txt", pid, nanos));

    let content = paths
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&temp_file, content.as_bytes()).map_err(|_| Error::from_hresult(E_FAIL))?;

    let quick_flag = if is_shift_pressed() { " --quick" } else { "" };
    let cmd = format!(
        "\"{}\"{} --paths-file \"{}\"",
        exe.to_string_lossy(),
        quick_flag,
        temp_file.to_string_lossy()
    );
    let mut cmd_wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();

    let mut si = STARTUPINFOW::default();
    si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    let mut pi = PROCESS_INFORMATION::default();

    let ok = unsafe {
        CreateProcessW(
            PCWSTR::null(),
            PWSTR(cmd_wide.as_mut_ptr()),
            None,
            None,
            false,
            CREATE_NO_WINDOW,
            None,
            None,
            &si,
            &mut pi,
        )
    };
    if ok.is_err() {
        return Err(Error::from_hresult(E_FAIL));
    }
    unsafe {
        let _ = windows::Win32::Foundation::CloseHandle(pi.hProcess);
        let _ = windows::Win32::Foundation::CloseHandle(pi.hThread);
    }
    Ok(())
}

// =========================================================================
// IExplorerCommand — Windows 11 top-level right-click menu entry ("Z-Converter")
// Deliberately does NOT register InfoTip so Z-Tag hover tooltips stay intact.
// =========================================================================

#[implement(IExplorerCommand)]
struct ZConvExplorerCommand;

impl IExplorerCommand_Impl for ZConvExplorerCommand_Impl {
    fn GetTitle(&self, _psiitemarray: Option<&IShellItemArray>) -> Result<PWSTR> {
        alloc_co_pwstr("Z-Converter")
    }

    fn GetIcon(&self, _psiitemarray: Option<&IShellItemArray>) -> Result<PWSTR> {
        if let Some(exe) = resolve_zconv_exe() {
            let icon_spec = format!("{},0", exe.to_string_lossy());
            return alloc_co_pwstr(&icon_spec);
        }
        Err(Error::from_hresult(E_FAIL))
    }

    fn GetToolTip(&self, _psiitemarray: Option<&IShellItemArray>) -> Result<PWSTR> {
        alloc_co_pwstr("Convert audio files with Z-Converter")
    }

    fn GetCanonicalName(&self) -> Result<GUID> {
        Ok(CLSID_ZCONV_EXPLORER_COMMAND)
    }

    fn GetState(&self, psiitemarray: Option<&IShellItemArray>, _foktobeslow: BOOL) -> Result<u32> {
        let paths = extract_paths(psiitemarray);
        if paths.is_empty() {
            return Ok(ECS_HIDDEN.0 as u32);
        }
        let any_supported = paths
            .iter()
            .any(|p| p.is_dir() || zconv_core::formats::is_supported_audio(p));
        if any_supported {
            Ok(ECS_ENABLED.0 as u32)
        } else {
            Ok(ECS_HIDDEN.0 as u32)
        }
    }

    fn Invoke(&self, psiitemarray: Option<&IShellItemArray>, _pbc: Option<&IBindCtx>) -> Result<()> {
        let paths = extract_paths(psiitemarray);
        if paths.is_empty() {
            return Ok(());
        }
        launch_zconv_with_paths(&paths)
    }

    fn GetFlags(&self) -> Result<u32> {
        Ok(ECF_DEFAULT.0 as u32)
    }

    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        Err(Error::from_hresult(E_NOTIMPL))
    }
}

// =========================================================================
// IClassFactory + DLL Exports
// =========================================================================

#[implement(IClassFactory)]
struct ZConvClassFactory {
    clsid: GUID,
}

impl IClassFactory_Impl for ZConvClassFactory_Impl {
    fn CreateInstance(
        &self,
        punkouter: Option<&windows::core::IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> Result<()> {
        if ppvobject.is_null() {
            return Err(Error::from_hresult(E_POINTER));
        }
        unsafe { *ppvobject = std::ptr::null_mut() };
        if punkouter.is_some() {
            return Err(Error::from_hresult(HRESULT(0x80040110u32 as i32))); // CLASS_E_NOAGGREGATION
        }

        if self.clsid == CLSID_ZCONV_EXPLORER_COMMAND {
            let cmd: IExplorerCommand = ZConvExplorerCommand.into();
            unsafe { cmd.query(riid, ppvobject).ok() }
        } else {
            Err(Error::from_hresult(CLASS_E_CLASSNOTAVAILABLE))
        }
    }

    fn LockServer(&self, flock: BOOL) -> Result<()> {
        if flock.as_bool() {
            DLL_REF_COUNT.fetch_add(1, Ordering::AcqRel);
        } else {
            DLL_REF_COUNT.fetch_sub(1, Ordering::AcqRel);
        }
        Ok(())
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllMain(
    hinst_dll: HMODULE,
    fdw_reason: u32,
    _lpv_reserved: *mut c_void,
) -> BOOL {
    if fdw_reason == DLL_PROCESS_ATTACH {
        MODULE_HANDLE.store(hinst_dll.0 as isize, Ordering::Release);
    }
    BOOL(1)
}

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() || rclsid.is_null() || riid.is_null() {
        return E_POINTER;
    }
    *ppv = std::ptr::null_mut();
    let clsid = *rclsid;
    if clsid != CLSID_ZCONV_EXPLORER_COMMAND {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = ZConvClassFactory { clsid }.into();
    factory.query(riid, ppv)
}

#[no_mangle]
pub unsafe extern "system" fn DllCanUnloadNow() -> HRESULT {
    if DLL_REF_COUNT.load(Ordering::Acquire) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}
