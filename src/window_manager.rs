// Borderless RS
// Copyright (c) 2026 Sklpp3r — https://github.com/Sklpp3r
// Licensed under the MIT License. See LICENSE for details.

//! Finding top-level windows and switching them to borderless fullscreen.
//!
//! Only standard window APIs are used (window styles and position).
//! Nothing is injected into games and their memory is never read or written.

use std::ffi::c_void;

use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
    MonitorFromWindow,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::BOOL;

/// A visible top-level window. `hwnd` is stored as `isize` so it can be kept in collections.
#[derive(Clone, Debug)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub title: String,
    pub exe_path: String,
    pub area: i64,
}

/// A window's original style and placement, used to restore it.
#[derive(Clone, Copy)]
pub struct SavedState {
    style: isize,
    ex_style: isize,
    /// Normal position plus whether the window was maximized.
    placement: WINDOWPLACEMENT,
}

#[cfg(feature = "demo")]
impl SavedState {
    /// A dummy state for demo windows that do not really exist.
    pub fn placeholder() -> Self {
        Self {
            style: 0,
            ex_style: 0,
            placement: unsafe { std::mem::zeroed() },
        }
    }
}

/// Styles removed to make a window borderless.
const BORDER_STYLES: u32 = WS_CAPTION
    | WS_THICKFRAME
    | WS_SYSMENU
    | WS_MINIMIZEBOX
    | WS_MAXIMIZEBOX
    | WS_BORDER
    | WS_DLGFRAME;
const BORDER_EX_STYLES: u32 =
    WS_EX_DLGMODALFRAME | WS_EX_CLIENTEDGE | WS_EX_STATICEDGE | WS_EX_WINDOWEDGE;

/// Processes whose windows are never listed.
const IGNORED_EXES: &[&str] = &["\\explorer.exe", "\\textinputhost.exe"];

fn to_hwnd(hwnd: isize) -> HWND {
    hwnd as HWND
}

/// Lists visible, titled, regular top-level windows of other processes.
pub fn list_windows() -> Vec<WindowInfo> {
    let mut windows: Vec<WindowInfo> = Vec::new();
    unsafe {
        EnumWindows(Some(enum_callback), &mut windows as *mut _ as LPARAM);
    }
    windows
}

unsafe extern "system" fn enum_callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        let windows = &mut *(lparam as *mut Vec<WindowInfo>);
        if let Some(info) = inspect_window(hwnd) {
            windows.push(info);
        }
    }
    1 // keep enumerating
}

unsafe fn inspect_window(hwnd: HWND) -> Option<WindowInfo> {
    unsafe {
        if IsWindowVisible(hwnd) == 0 || !GetWindow(hwnd, GW_OWNER).is_null() {
            return None;
        }
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if ex_style & WS_EX_TOOLWINDOW != 0 || is_cloaked(hwnd) {
            return None;
        }

        let title = window_title(hwnd)?;

        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == GetCurrentProcessId() {
            return None;
        }
        let exe_path = process_path(pid)?;
        let exe_lower = exe_path.to_lowercase();
        if IGNORED_EXES.iter().any(|exe| exe_lower.ends_with(exe)) {
            return None;
        }

        let mut rect: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut rect);
        let width = (rect.right - rect.left) as i64;
        let height = (rect.bottom - rect.top) as i64;
        if IsIconic(hwnd) == 0 && (width < 120 || height < 80) {
            return None;
        }

        Some(WindowInfo {
            hwnd: hwnd as isize,
            title,
            exe_path,
            area: width * height,
        })
    }
}

/// Hidden ("cloaked") UWP windows report as visible but are not on screen.
unsafe fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    let result = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            &mut cloaked as *mut u32 as *mut c_void,
            std::mem::size_of::<u32>() as u32,
        )
    };
    result == 0 && cloaked != 0
}

unsafe fn window_title(hwnd: HWND) -> Option<String> {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return None;
        }
        let mut buf = vec![0u16; len as usize + 1];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        let title = String::from_utf16_lossy(&buf[..copied.max(0) as usize]);
        (!title.trim().is_empty()).then_some(title)
    }
}

/// Full .exe path of a process. Uses the lowest access right Windows offers (no memory access).
fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok =
            QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        (ok != 0 && len > 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

pub fn is_alive(hwnd: isize) -> bool {
    unsafe { IsWindow(to_hwnd(hwnd)) != 0 }
}

/// Bounds of the monitor the window is (mostly) on.
fn monitor_rect(hwnd: HWND) -> RECT {
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(monitor, &mut info);
        info.rcMonitor
    }
}

/// Removes the window frame and stretches the window over its current monitor.
/// Returns the original state so the change can be undone.
pub fn make_borderless(hwnd: isize) -> Result<SavedState, String> {
    unsafe {
        let hwnd = to_hwnd(hwnd);
        if IsWindow(hwnd) == 0 {
            return Err("The window no longer exists.".into());
        }
        // Remember where the window was (including maximized state) before touching it.
        let mut placement: WINDOWPLACEMENT = std::mem::zeroed();
        placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        if GetWindowPlacement(hwnd, &mut placement) == 0 {
            return Err("Could not read the window's position.".into());
        }

        if IsIconic(hwnd) != 0 || IsZoomed(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }

        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let saved = SavedState {
            style,
            ex_style,
            placement,
        };

        SetWindowLongPtrW(hwnd, GWL_STYLE, (style as u32 & !BORDER_STYLES) as isize);
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            (ex_style as u32 & !BORDER_EX_STYLES) as isize,
        );

        let m = monitor_rect(hwnd);
        let moved = SetWindowPos(
            hwnd,
            HWND_TOP,
            m.left,
            m.top,
            m.right - m.left,
            m.bottom - m.top,
            SWP_FRAMECHANGED | SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
        );
        let still_framed = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 & WS_CAPTION != 0;
        if moved == 0 || still_framed {
            return Err(
                "Could not change the window. If the game runs as administrator, \
                        run Borderless RS as administrator too."
                    .into(),
            );
        }

        SetForegroundWindow(hwnd);
        Ok(saved)
    }
}

/// Puts back the window's frame at its original size, and brings it to the front.
///
/// The window keeps its original size (the game's resolution). Only its position is
/// moved, if needed, so the title bar is on screen and the window can be grabbed.
pub fn restore(hwnd: isize, saved: &SavedState) -> Result<(), String> {
    unsafe {
        let hwnd = to_hwnd(hwnd);
        if IsWindow(hwnd) == 0 {
            return Err("The window no longer exists.".into());
        }

        SetWindowLongPtrW(hwnd, GWL_STYLE, saved.style);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, saved.ex_style);

        // Make Windows redraw the frame with the restored styles.
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER,
        );

        let mut placement = saved.placement;
        placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        placement.flags = 0;
        if placement.showCmd != SW_SHOWMAXIMIZED as u32 {
            placement.showCmd = SW_SHOWNORMAL as u32;
        }
        placement.rcNormalPosition =
            keep_title_bar_visible(placement.rcNormalPosition, &work_area(hwnd));
        SetWindowPlacement(hwnd, &placement);
        SetForegroundWindow(hwnd);

        let had_frame = saved.style as u32 & WS_CAPTION == WS_CAPTION;
        let has_frame = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION;
        if had_frame && !has_frame {
            return Err(
                "Could not restore the window. If the game runs as administrator, \
                        run Borderless RS as administrator too."
                    .into(),
            );
        }
        Ok(())
    }
}

/// Same size; moved only so its top-left corner is inside the work area.
fn keep_title_bar_visible(r: RECT, area: &RECT) -> RECT {
    let width = r.right - r.left;
    let height = r.bottom - r.top;
    let mut left = r.left;
    let mut top = r.top;
    if left + width > area.right {
        left = area.right - width;
    }
    if top + height > area.bottom {
        top = area.bottom - height;
    }
    left = left.max(area.left);
    top = top.max(area.top);
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// Usable area of the window's monitor (without the taskbar), in workspace coordinates.
fn work_area(hwnd: HWND) -> RECT {
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(monitor, &mut info);
        // WINDOWPLACEMENT uses workspace coordinates: origin at the work area's top-left
        // on the primary monitor. Converting keeps it right when the taskbar is on top/left.
        let primary = MonitorFromWindow(std::ptr::null_mut(), MONITOR_DEFAULTTOPRIMARY);
        let mut primary_info: MONITORINFO = std::mem::zeroed();
        primary_info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(primary, &mut primary_info);
        let dx = primary_info.rcWork.left - primary_info.rcMonitor.left;
        let dy = primary_info.rcWork.top - primary_info.rcMonitor.top;
        let w = info.rcWork;
        RECT {
            left: w.left - dx,
            top: w.top - dy,
            right: w.right - dx,
            bottom: w.bottom - dy,
        }
    }
}
