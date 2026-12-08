// Borderless RS
// Copyright (c) 2026 Sklpp3r — https://github.com/Sklpp3r
// Licensed under the MIT License. See LICENSE for details.

//! Reading and reducing this app's own memory usage.

use windows_sys::Win32::System::ProcessStatus::{
    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};

/// Memory used by this app in MB — the same value as Task Manager's "Memory" column.
pub fn usage_mb() -> f64 {
    unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let ok = K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut counters as *mut _ as *mut PROCESS_MEMORY_COUNTERS,
            counters.cb,
        );
        if ok == 0 {
            return 0.0;
        }
        let bytes = if counters.PrivateWorkingSetSize > 0 {
            counters.PrivateWorkingSetSize
        } else {
            counters.WorkingSetSize
        };
        bytes as f64 / (1024.0 * 1024.0)
    }
}

/// Give unused memory pages back to Windows, freeing physical RAM.
/// Pages are loaded back automatically when needed; no data is lost.
pub fn trim() {
    unsafe {
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}
