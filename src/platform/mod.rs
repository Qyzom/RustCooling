use std::time::Duration;

#[allow(dead_code)]
pub fn open_path_or_url(target: &str) {
    #[cfg(windows)]
    unsafe {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        let wide: Vec<u16> = std::ffi::OsStr::new(target)
            .encode_wide()
            .chain(Some(0))
            .collect();
        let op: Vec<u16> = std::ffi::OsStr::new("open")
            .encode_wide()
            .chain(Some(0))
            .collect();
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        );
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
    }
}

#[allow(dead_code)]
pub fn is_headless_environment() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::env::var("DISPLAY").is_err() && std::env::var("WAYLAND_DISPLAY").is_err()
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

#[allow(dead_code)]
pub fn trim_process_memory() {
    #[cfg(target_os = "linux")]
    unsafe {
        libc::malloc_trim(0);
    }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet;
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        EmptyWorkingSet(GetCurrentProcess());
    }
}

#[cfg(windows)]
pub fn set_process_high_priority() {
    unsafe {
        use windows_sys::Win32::System::Threading::{
            GetCurrentProcess, SetPriorityClass, ABOVE_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS,
        };
        if SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS) == 0 {
            SetPriorityClass(GetCurrentProcess(), ABOVE_NORMAL_PRIORITY_CLASS);
        }
    }
}

#[cfg(windows)]
pub fn focus_existing_window() {
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            BringWindowToTop, FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
        };
        let title: Vec<u16> = "RustCooling\0".encode_utf16().collect();
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
            BringWindowToTop(hwnd);
        }
    }
}

#[cfg(not(windows))]
#[allow(dead_code)]
pub fn is_hardware_access_granted(vid: u16, pid: u16) -> bool {
    let etc_rule = std::path::Path::new("/etc/udev/rules.d/99-idcooling.rules");
    let usr_rule = std::path::Path::new("/usr/lib/udev/rules.d/99-idcooling.rules");
    if etc_rule.exists() || usr_rule.exists() {
        return true;
    }

    if let Ok(api) = hidapi::HidApi::new() {
        if api.open(vid, pid).is_ok() {
            return true;
        }
    }
    false
}

#[cfg(not(windows))]
#[allow(dead_code)]
pub fn request_udev_setup(vid: u16, pid: u16) -> bool {
    let script = format!(
        "echo '# ID-COOLING FX Series LCD Display (VID {vid:04X}, PID {pid:04X})\nSUBSYSTEM==\"usb\", ATTRS{{idVendor}}==\"{vid:04x}\", ATTRS{{idProduct}}==\"{pid:04x}\", MODE=\"0666\", TAG+=\"uaccess\"\nSUBSYSTEM==\"hidraw\", ATTRS{{idVendor}}==\"{vid:04x}\", ATTRS{{idProduct}}==\"{pid:04x}\", MODE=\"0666\", TAG+=\"uaccess\"' > /etc/udev/rules.d/99-idcooling.rules && udevadm control --reload-rules && udevadm trigger"
    );

    if let Ok(st) = std::process::Command::new("pkexec")
        .arg("sh")
        .arg("-c")
        .arg(&script)
        .status()
    {
        if st.success() {
            std::thread::sleep(Duration::from_millis(500));
            return is_hardware_access_granted(vid, pid);
        }
    }

    if let Ok(st) = std::process::Command::new("sudo")
        .arg("sh")
        .arg("-c")
        .arg(&script)
        .status()
    {
        if st.success() {
            std::thread::sleep(Duration::from_millis(500));
            return is_hardware_access_granted(vid, pid);
        }
    }

    false
}
