//! Reads under HKEY_CURRENT_USER, called straight from the window.
//! Running reg.exe from a window program opens a console each time, which is slow.
#![cfg(windows)]

use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;

#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(key: isize, sub_key: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, len: *mut u32) -> i32;
}

const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
const RRF_RT_REG_DWORD: u32 = 0x10;
const ERROR_SUCCESS: i32 = 0;

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

/// A DWORD value under HKCU\`key`, if it is there.
pub fn get_dword(key: &str, name: &str) -> Option<u32> {
    let (k, n) = (wide(key), wide(name));
    let mut value: u32 = 0;
    let mut len = std::mem::size_of::<u32>() as u32;
    // SAFETY: NUL-terminated strings that outlive the call; `data` points at a u32
    // and `len` holds its size, as RRF_RT_REG_DWORD requires.
    let status = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&mut value as *mut u32).cast(), &mut len)
    };
    (status == ERROR_SUCCESS).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_dword_or_nothing() {
        // Always present on Windows 10 and 11, 0 or 1.
        let v = get_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme");
        assert!(matches!(v, None | Some(0) | Some(1)));
        assert_eq!(get_dword(r"Software\DownloadFastNoSuchKey", "x"), None);
    }
}
