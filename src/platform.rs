//! Platform edge. On Windows these use Win32 directly; elsewhere they read
//! procfs so the same source can be built and tested on the bench.

use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct ProcInfo {
    pub pid: u32,
    pub ppid: u32,
    pub name: String,
    pub mem_kb: u64,
}

#[cfg(windows)]
pub fn is_hidden(md: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    md.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0
}

#[cfg(not(windows))]
pub fn is_hidden(_md: &fs::Metadata) -> bool {
    false
}

#[cfg(windows)]
pub fn drives() -> Vec<PathBuf> {
    let mut found = Vec::new();
    for b in b'A'..=b'Z' {
        let root = format!("{}:\\", b as char);
        let p = PathBuf::from(&root);
        if p.exists() {
            found.push(p);
        }
    }
    found
}

#[cfg(not(windows))]
pub fn drives() -> Vec<PathBuf> {
    vec![PathBuf::from("/")]
}

#[cfg(windows)]
pub fn processes() -> Vec<ProcInfo> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                out.push(ProcInfo {
                    pid: entry.th32ProcessID,
                    ppid: entry.th32ParentProcessID,
                    name: String::from_utf16_lossy(&entry.szExeFile[..end]),
                    mem_kb: 0,
                });
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    out
}

#[cfg(not(windows))]
pub fn processes() -> Vec<ProcInfo> {
    let mut out = Vec::new();
    let entries = match fs::read_dir("/proc") {
        Ok(e) => e,
        Err(_) => return out,
    };
    for item in entries.flatten() {
        let name = item.file_name();
        let name = name.to_string_lossy();
        let pid: u32 = match name.parse() {
            Ok(p) => p,
            Err(_) => continue,
        };
        let comm = fs::read_to_string(item.path().join("comm"))
            .unwrap_or_else(|_| "?".to_string())
            .trim()
            .to_string();
        let mut ppid = 0u32;
        let mut mem_kb = 0u64;
        if let Ok(status) = fs::read_to_string(item.path().join("status")) {
            for line in status.lines() {
                if let Some(v) = line.strip_prefix("PPid:") {
                    ppid = v.trim().parse().unwrap_or(0);
                } else if let Some(v) = line.strip_prefix("VmRSS:") {
                    mem_kb = v
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0);
                }
            }
        }
        out.push(ProcInfo {
            pid,
            ppid,
            name: comm,
            mem_kb,
        });
    }
    out
}

#[cfg(windows)]
pub fn kill(pid: u32, force: bool) -> Result<(), String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    let _ = force;
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if handle.is_null() {
            return Err(format!("cannot open process {}: {}", pid, std::io::Error::last_os_error()));
        }
        let ok = TerminateProcess(handle, 1);
        CloseHandle(handle);
        if ok == 0 {
            Err(format!("cannot terminate process {}", pid))
        } else {
            Ok(())
        }
    }
}

#[cfg(not(windows))]
pub fn kill(pid: u32, force: bool) -> Result<(), String> {
    let sig = if force { "KILL" } else { "TERM" };
    let status = std::process::Command::new("kill")
        .arg(format!("-{}", sig))
        .arg(pid.to_string())
        .status();
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("kill exited {}", s)),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(windows)]
pub fn system_info() -> Vec<(String, String)> {
    use windows_sys::Win32::System::SystemInformation::{
        GetSystemInfo, GlobalMemoryStatusEx, MEMORYSTATUSEX, SYSTEM_INFO,
    };

    let mut rows = Vec::new();
    unsafe {
        let mut si: SYSTEM_INFO = std::mem::zeroed();
        GetSystemInfo(&mut si);
        rows.push((
            "logical_cpus".into(),
            si.dwNumberOfProcessors.to_string(),
        ));
        rows.push(("arch".into(), "x86_64".into()));

        let mut ms: MEMORYSTATUSEX = std::mem::zeroed();
        ms.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut ms) != 0 {
            rows.push(("memory_total".into(), crate::fmt::human_bytes(ms.ullTotalPhys)));
            rows.push(("memory_free".into(), crate::fmt::human_bytes(ms.ullAvailPhys)));
            rows.push(("memory_load".into(), format!("{}%", ms.dwMemoryLoad)));
        }
    }
    rows.push((
        "host".into(),
        std::env::var("COMPUTERNAME").unwrap_or_else(|_| "unknown".into()),
    ));
    rows.push((
        "user".into(),
        std::env::var("USERNAME").unwrap_or_else(|_| "unknown".into()),
    ));
    rows
}

#[cfg(not(windows))]
pub fn system_info() -> Vec<(String, String)> {
    let mut rows = Vec::new();
    let cpu = fs::read_to_string("/proc/cpuinfo")
        .unwrap_or_default()
        .lines()
        .filter(|l| l.starts_with("processor"))
        .count();
    rows.push(("logical_cpus".into(), cpu.to_string()));

    if let Ok(mem) = fs::read_to_string("/proc/meminfo") {
        for line in mem.lines() {
            if let Some(v) = line.strip_prefix("MemTotal:") {
                let kb: u64 = v.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
                rows.push(("memory_total".into(), crate::fmt::human_bytes(kb * 1024)));
            } else if let Some(v) = line.strip_prefix("MemAvailable:") {
                let kb: u64 = v.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
                rows.push(("memory_free".into(), crate::fmt::human_bytes(kb * 1024)));
            }
        }
    }
    rows.push((
        "host".into(),
        fs::read_to_string("/etc/hostname")
            .unwrap_or_default()
            .trim()
            .to_string(),
    ));
    rows.push((
        "user".into(),
        std::env::var("USER").unwrap_or_else(|_| "unknown".into()),
    ));
    rows
}
