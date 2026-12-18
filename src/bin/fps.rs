//! Fast process list. Win32 ToolHelp on Windows, procfs elsewhere.

use std::io::Write;
use swiftcore::{args, fastio, fmt, platform};

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &["pid", "name"], &['s', 'h']);
    if p.has('h') {
        eprintln!("usage: fps [--pid N] [--name text] [-s sort-by-memory]");
        std::process::exit(2);
    }
    let pid_filter = p.opt("pid").and_then(|s| s.parse::<u32>().ok());
    let name_filter = p.opt("name").map(str::to_lowercase);

    let mut procs = platform::processes();
    if let Some(pid) = pid_filter {
        procs.retain(|x| x.pid == pid);
    }
    if let Some(name) = &name_filter {
        procs.retain(|x| x.name.to_lowercase().contains(name));
    }
    if p.has('s') {
        procs.sort_by(|a, b| b.mem_kb.cmp(&a.mem_kb));
    } else {
        procs.sort_by_key(|x| x.pid);
    }

    let pid_w = procs.iter().map(|x| x.pid.to_string().len()).max().unwrap_or(3).max(3);
    let name_w = procs.iter().map(|x| x.name.len()).max().unwrap_or(8).max(8);
    let mut out = fastio::out();
    writeln!(out, "{}  {}  {:>7}  {}", fmt::pad("PID", pid_w), fmt::pad("Name", name_w), "Mem", "Parent").unwrap();
    for x in &procs {
        writeln!(
            out,
            "{}  {}  {:>7}  {}",
            fmt::pad(&x.pid.to_string(), pid_w),
            fmt::pad(&x.name, name_w),
            if x.mem_kb == 0 { "-".into() } else { fmt::human_bytes(x.mem_kb * 1024) },
            x.ppid
        )
        .unwrap();
    }
    writeln!(out, "\n{} process(es)", procs.len()).unwrap();
}
