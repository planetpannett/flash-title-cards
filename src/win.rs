//! The few Windows calls the app needs (single instance, bringing the window forward, start
//! with Windows, opening links and folders). On other systems these do nothing, so the rest
//! of the app can be built and tested anywhere.
#![allow(dead_code)]

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::os::windows::process::CommandExt;

    type H = isize;
    pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;

    #[repr(C)]
    pub struct MSG {
        pub hwnd: H,
        pub message: u32,
        pub wparam: usize,
        pub lparam: isize,
        pub time: u32,
        pub pt_x: i32,
        pub pt_y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> H;
        fn ShowWindow(hwnd: H, cmd: i32) -> i32;
        fn SetForegroundWindow(hwnd: H) -> i32;
        fn IsIconic(hwnd: H) -> i32;
        fn MessageBoxW(hwnd: H, text: *const u16, caption: *const u16, kind: u32) -> i32;
        fn PeekMessageW(msg: *mut MSG, hwnd: H, min: u32, max: u32, remove: u32) -> i32;
        fn TranslateMessage(msg: *const MSG) -> i32;
        fn DispatchMessageW(msg: *const MSG) -> isize;
        fn MsgWaitForMultipleObjects(count: u32, handles: *const H, wait_all: i32, ms: u32, mask: u32) -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attrs: *const c_void, owner: i32, name: *const u16) -> H;
        fn OpenMutexW(access: u32, inherit: i32, name: *const u16) -> H;
        fn GetLastError() -> u32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> H;
        fn GetExitCodeProcess(h: H, code: *mut u32) -> i32;
        fn CloseHandle(h: H) -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn SetCurrentProcessExplicitAppUserModelID(id: *const u16) -> i32;
    }

    pub fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// True if another copy already holds this named mutex. Our copy is kept for the life of
    /// the process.
    pub fn already_running(name: &str) -> bool {
        let n = wide(name);
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, n.as_ptr());
            h != 0 && GetLastError() == 183 // ERROR_ALREADY_EXISTS
        }
    }

    /// True if some process holds this named mutex (doesn't take it)
    pub fn mutex_exists(name: &str) -> bool {
        let n = wide(name);
        unsafe {
            let h = OpenMutexW(0x0010_0000, 0, n.as_ptr()); // SYNCHRONIZE
            if h != 0 {
                CloseHandle(h);
                true
            } else {
                false
            }
        }
    }

    pub fn focus_window(title: &str) -> bool {
        let t = wide(title);
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), t.as_ptr());
            if hwnd == 0 {
                return false;
            }
            ShowWindow(hwnd, if IsIconic(hwnd) != 0 { 9 } else { 5 }); // SW_RESTORE / SW_SHOW
            SetForegroundWindow(hwnd);
            true
        }
    }

    pub fn message_box(title: &str, text: &str) {
        let (t, m) = (wide(title), wide(text));
        unsafe {
            MessageBoxW(0, m.as_ptr(), t.as_ptr(), 0x40 | 0x10000);
        }
    }

    pub fn process_alive(pid: u32) -> bool {
        unsafe {
            let h = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
            if h == 0 {
                return false;
            }
            let mut code = 0u32;
            let ok = GetExitCodeProcess(h, &mut code) != 0;
            CloseHandle(h);
            ok && code == 259 // STILL_ACTIVE
        }
    }

    pub fn set_app_id() {
        let id = wide("FlashTitleCards.App");
        unsafe {
            SetCurrentProcessExplicitAppUserModelID(id.as_ptr());
        }
    }

    /// Wait up to `ms` for window messages and handle them (the tray icon needs this).
    pub fn pump_messages(ms: u32) -> bool {
        let mut quit = false;
        unsafe {
            MsgWaitForMultipleObjects(0, std::ptr::null(), 0, ms, 0x04FF); // QS_ALLINPUT
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, 0, 0, 0, 1) != 0 {
                if msg.message == 0x0012 {
                    quit = true; // WM_QUIT
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        quit
    }

    pub fn open(target: &str) {
        let _ = std::process::Command::new("explorer.exe").arg(target).spawn();
    }

    pub fn open_url(url: &str) {
        let _ = std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    pub fn spawn_detached(exe: &std::path::Path, args: &[&str]) -> bool {
        std::process::Command::new(exe).args(args).creation_flags(DETACHED_PROCESS).spawn().is_ok()
    }

    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const RUN_VALUE: &str = "FlashTitleCards";

    pub fn set_start_with_windows(on: bool) {
        use winreg::enums::*;
        let hkcu = winreg::RegKey::predef(HKEY_CURRENT_USER);
        if let Ok((key, _)) = hkcu.create_subkey(RUN_KEY) {
            if on {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = key.set_value(RUN_VALUE, &format!("\"{}\" --background", exe.display()));
                }
            } else {
                let _ = key.delete_value(RUN_VALUE);
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn already_running(_name: &str) -> bool {
        false
    }
    pub fn focus_window(_title: &str) -> bool {
        false
    }
    pub fn mutex_exists(_name: &str) -> bool {
        false
    }
    pub fn message_box(title: &str, text: &str) {
        eprintln!("{title}: {text}");
    }
    pub fn process_alive(pid: u32) -> bool {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    }
    pub fn set_app_id() {}
    pub fn pump_messages(ms: u32) -> bool {
        std::thread::sleep(std::time::Duration::from_millis(ms as u64));
        false
    }
    pub fn open(target: &str) {
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
    }
    pub fn open_url(url: &str) {
        open(url)
    }
    pub fn spawn_detached(exe: &std::path::Path, args: &[&str]) -> bool {
        std::process::Command::new(exe).args(args).spawn().is_ok()
    }
    pub fn set_start_with_windows(_on: bool) {}
}

pub use imp::*;
