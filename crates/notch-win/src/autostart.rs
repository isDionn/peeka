//! Start with Windows: the per-user Run key only (`HKCU\...\Run`, value `notch`). Never HKLM. The value text comes
//! from `notch_core::supervise::run_value` (tested there); this is just the registry call.

/// On: write `"<this exe>" --autostart`. Off: delete the value (already gone is fine).
#[cfg(windows)]
pub fn set(on: bool) -> Result<(), String> {
    use notch_core::supervise::{run_value, RUN_KEY, RUN_VALUE_NAME};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    let key = crate::to_wide(RUN_KEY);
    let name = crate::to_wide(RUN_VALUE_NAME);
    let code = if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let data = crate::to_wide(&run_value(&exe));
        // SAFETY: NUL-terminated wide strings that outlive the call; cbData is the byte length including the NUL.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                (data.len() * 2) as u32,
            )
        }
    } else {
        // SAFETY: as above.
        match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr())) } {
            ERROR_FILE_NOT_FOUND => ERROR_SUCCESS,
            other => other,
        }
    };
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("Run key: {}", code.0))
    }
}

/// Read-only: what `notch_core::supervise::autostart_problem` says about the two registry values.
#[cfg(windows)]
pub fn problem() -> Option<&'static str> {
    use notch_core::supervise::{autostart_problem, run_value, RUN_KEY, RUN_VALUE_NAME};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RRF_RT_REG_SZ};
    let read = |key: &str, flags| {
        let (key, name) = (crate::to_wide(key), crate::to_wide(RUN_VALUE_NAME));
        let mut buf = [0u16; 1024];
        let mut len = std::mem::size_of_val(&buf) as u32;
        // SAFETY: NUL-terminated names; `len` is the buffer's size in bytes.
        let code = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), flags, None, Some(buf.as_mut_ptr().cast()), Some(&mut len))
        };
        (code == ERROR_SUCCESS).then(|| (buf, len as usize))
    };
    let exe = std::env::current_exe().ok()?;
    let run = read(RUN_KEY, RRF_RT_REG_SZ).map(|(b, len)| String::from_utf16_lossy(&b[..(len / 2).saturating_sub(1)]));
    let approved = read(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run", RRF_RT_REG_BINARY)
        .map(|(b, _)| b[0].to_le_bytes()[0]);
    autostart_problem(run.as_deref(), &run_value(&exe), approved)
}

#[cfg(not(windows))]
pub fn problem() -> Option<&'static str> {
    None
}

#[cfg(not(windows))]
pub fn set(_on: bool) -> Result<(), String> {
    Ok(())
}

/// Explorer's right-click "Send to <product> Shelf" on files and folders, per user (`HKCU\Software\Classes`; on
/// Windows 11 under "Show more options"). The uninstaller removes the same keys (`windows/hooks.nsh`).
#[cfg(windows)]
pub fn explorer_menu(on: bool) -> Result<(), String> {
    use notch_core::brand::{CODE_NAME, PRODUCT_NAME};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{RegDeleteTreeW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    let set = |key: &str, name: &str, data: &str| {
        let (key, name, data) = (crate::to_wide(key), crate::to_wide(name), crate::to_wide(data));
        // SAFETY: NUL-terminated wide strings that outlive the call; cbData is the byte length including the NUL.
        let code = unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), REG_SZ.0, Some(data.as_ptr().cast()), (data.len() * 2) as u32)
        };
        (code == ERROR_SUCCESS).then_some(()).ok_or(format!("Explorer menu: {}", code.0))
    };
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    for class in ["*", "Directory"] {
        let verb = format!(r"Software\Classes\{class}\shell\{CODE_NAME}.shelf");
        if on {
            set(&verb, "", &format!("Send to {PRODUCT_NAME} Shelf"))?;
            set(&verb, "Icon", &exe.to_string_lossy())?;
            set(&format!(r"{verb}\command"), "", &notch_core::supervise::shelf_command(&exe))?;
        } else {
            let wide = crate::to_wide(&verb);
            // SAFETY: as above; only our own verb key goes.
            let code = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(wide.as_ptr())) };
            if code != ERROR_SUCCESS && code != ERROR_FILE_NOT_FOUND {
                return Err(format!("Explorer menu: {}", code.0));
            }
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn explorer_menu(_on: bool) -> Result<(), String> {
    Ok(())
}
