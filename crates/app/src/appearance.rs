//! Dark or light: the person's choice, or Windows' own setting when they chose "Match Windows".

use downloadfast_core::Config;

/// Whether the system can tell us its light/dark setting, so "Match Windows" is offered.
pub const CAN_FOLLOW_SYSTEM: bool = cfg!(windows);

/// Windows' "app mode" (Settings > Personalization > Colors): Some(true) when dark.
#[cfg(windows)]
pub fn system_prefers_dark() -> Option<bool> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            key: isize,
            sub_key: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut c_void,
            len: *mut u32,
        ) -> i32;
    }
    const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    const RRF_RT_REG_DWORD: u32 = 0x10;
    let wide = |s: &str| std::ffi::OsStr::new(s).encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value = wide("AppsUseLightTheme");
    let mut light: u32 = 1;
    let mut len = std::mem::size_of::<u32>() as u32;
    // SAFETY: the strings are NUL-terminated and live across the call; `data`
    // points at a u32 and `len` holds its size, as RRF_RT_REG_DWORD requires.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut light as *mut u32).cast(),
            &mut len,
        )
    };
    (status == 0).then_some(light == 0)
}

#[cfg(not(windows))]
pub fn system_prefers_dark() -> Option<bool> {
    None
}

/// Dark mode as shown: Windows' setting when following it (if it can be read), else the saved one.
pub fn is_dark(follow_system: bool, saved_dark: bool) -> bool {
    if follow_system {
        system_prefers_dark().unwrap_or(saved_dark)
    } else {
        saved_dark
    }
}

pub fn config_is_dark(c: &Config) -> bool {
    is_dark(c.follow_system_theme, c.dark_mode)
}
