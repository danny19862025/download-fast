//! Small reads and writes under HKEY_CURRENT_USER, called straight from the window.
//! Running reg.exe from a window program opens a console each time, which is slow.
#![cfg(windows)]

use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;

#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(key: isize, sub_key: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, len: *mut u32) -> i32;
    fn RegSetKeyValueW(key: isize, sub_key: *const u16, value: *const u16, kind: u32, data: *const c_void, len: u32) -> i32;
    fn RegDeleteKeyValueW(key: isize, sub_key: *const u16, value: *const u16) -> i32;
}

const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
const RRF_RT_ANY: u32 = 0xffff;
const RRF_RT_REG_DWORD: u32 = 0x10;
const REG_SZ: u32 = 1;
const ERROR_SUCCESS: i32 = 0;
const ERROR_FILE_NOT_FOUND: i32 = 2;

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

/// Is there a value `name` under HKCU\`key`?
pub fn has_value(key: &str, name: &str) -> bool {
    let (k, n) = (wide(key), wide(name));
    // SAFETY: NUL-terminated strings that outlive the call; no data buffer is asked for.
    let status = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), RRF_RT_ANY, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut())
    };
    status == ERROR_SUCCESS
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

/// Write a text value under HKCU\`key`, creating the key if needed.
pub fn set_string(key: &str, name: &str, data: &str) -> std::io::Result<()> {
    let (k, n, d) = (wide(key), wide(name), wide(data));
    let bytes = (d.len() * 2) as u32;
    // SAFETY: NUL-terminated strings that outlive the call; `bytes` is the size of `d`
    // including its terminating NUL, as REG_SZ requires.
    let status = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), REG_SZ, d.as_ptr().cast(), bytes) };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(status))
    }
}

/// Remove a value under HKCU\`key`; a value that isn't there is fine.
pub fn delete_value(key: &str, name: &str) -> std::io::Result<()> {
    let (k, n) = (wide(key), wide(name));
    // SAFETY: NUL-terminated strings that outlive the call.
    let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr()) };
    match status {
        ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
        e => Err(std::io::Error::from_raw_os_error(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_read_delete_round_trip() {
        let key = r"Software\DownloadFastTest";
        let name = format!("probe-{}", std::process::id());
        set_string(key, &name, "x").unwrap();
        assert!(has_value(key, &name));
        delete_value(key, &name).unwrap();
        assert!(!has_value(key, &name));
        delete_value(key, &name).unwrap(); // already gone is fine
        assert_eq!(get_dword(key, &name), None);

        #[link(name = "advapi32")]
        extern "system" {
            fn RegDeleteKeyW(key: isize, sub_key: *const u16) -> i32;
        }
        // SAFETY: a NUL-terminated string that outlives the call.
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, wide(key).as_ptr()) };
    }
}
