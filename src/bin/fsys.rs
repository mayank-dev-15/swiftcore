//! Fast system snapshot. Win32 API on Windows, procfs elsewhere.

use std::io::Write;
use swiftcore::{args, fastio, fmt, platform};

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &[], &['h']);
    if p.has('h') {
        eprintln!("usage: fsys");
        std::process::exit(2);
    }
    let rows = platform::system_info();
    let key_w = rows.iter().map(|r| r.0.len()).max().unwrap_or(4);
    let mut out = fastio::out();
    writeln!(out, "swiftcore system snapshot").unwrap();
    writeln!(out, "{}", "-".repeat(25)).unwrap();
    for (key, value) in rows {
        writeln!(out, "{}: {}", fmt::pad(&key, key_w), value).unwrap();
    }
}
