//! Start Download Fast in the background, fully detached from whoever started us:
//! no console, no inherited pipes or handles, its own process group.

use anyhow::Result;

pub struct Detached {
    #[cfg(unix)]
    child: std::process::Child,
    #[cfg(windows)]
    process: win::Handle,
}

impl Detached {
    /// Has the process already ended?
    pub fn exited(&mut self) -> bool {
        #[cfg(unix)]
        return matches!(self.child.try_wait(), Ok(Some(_)));
        #[cfg(windows)]
        return unsafe { win::WaitForSingleObject(self.process, 0) == 0 };
    }
}

#[cfg(windows)]
impl Drop for Detached {
    fn drop(&mut self) {
        unsafe { win::CloseHandle(self.process) };
    }
}

/// Run this program again with `args`.
pub fn detached(args: &[&str]) -> Result<Detached> {
    let exe = std::env::current_exe()?;
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        use std::process::{Command, Stdio};
        let child = Command::new(exe)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()?;
        Ok(Detached { child })
    }
    #[cfg(windows)]
    {
        let mut line = format!("\"{}\"", exe.display());
        for a in args {
            line.push(' ');
            line.push_str(a);
        }
        Ok(Detached { process: win::create_process(&line)? })
    }
}

#[cfg(windows)]
#[allow(non_snake_case, clippy::upper_case_acronyms)]
mod win {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    pub type Handle = *mut c_void;

    #[repr(C)]
    struct STARTUPINFOW {
        cb: u32,
        lpReserved: *mut u16,
        lpDesktop: *mut u16,
        lpTitle: *mut u16,
        dwX: u32,
        dwY: u32,
        dwXSize: u32,
        dwYSize: u32,
        dwXCountChars: u32,
        dwYCountChars: u32,
        dwFillAttribute: u32,
        dwFlags: u32,
        wShowWindow: u16,
        cbReserved2: u16,
        lpReserved2: *mut u8,
        hStdInput: Handle,
        hStdOutput: Handle,
        hStdError: Handle,
    }

    #[repr(C)]
    struct PROCESS_INFORMATION {
        hProcess: Handle,
        hThread: Handle,
        dwProcessId: u32,
        dwThreadId: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateProcessW(
            app: *const u16,
            cmd: *mut u16,
            pattr: *mut c_void,
            tattr: *mut c_void,
            inherit: i32,
            flags: u32,
            env: *mut c_void,
            cwd: *const u16,
            si: *mut STARTUPINFOW,
            pi: *mut PROCESS_INFORMATION,
        ) -> i32;
        pub fn CloseHandle(h: Handle) -> i32;
        pub fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
    }

    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_UNICODE_ENVIRONMENT: u32 = 0x0000_0400;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub fn create_process(command_line: &str) -> std::io::Result<Handle> {
        let base = CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP | CREATE_UNICODE_ENVIRONMENT;
        // Leave the browser's job object when allowed, so closing the browser
        // does not stop downloads; fall back if the job forbids it.
        for flags in [base | CREATE_BREAKAWAY_FROM_JOB, base] {
            let mut cmd: Vec<u16> = std::ffi::OsStr::new(command_line).encode_wide().chain(Some(0)).collect();
            let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
            si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
            let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
            let ok = unsafe {
                CreateProcessW(
                    std::ptr::null(),
                    cmd.as_mut_ptr(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    0, // inherit no handles at all
                    flags,
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    &mut si,
                    &mut pi,
                )
            };
            if ok != 0 {
                unsafe { CloseHandle(pi.hThread) };
                return Ok(pi.hProcess);
            }
            if flags == base {
                return Err(std::io::Error::last_os_error());
            }
        }
        unreachable!()
    }
}
