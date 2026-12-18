//! File metadata dump: type, size, times, permissions/attributes.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use swiftcore::{args, fastio, fmt};

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &[], &['h']);
    if p.has('h') || p.positional.is_empty() {
        eprintln!("usage: fstat <path>...");
        std::process::exit(2);
    }
    let mut out = fastio::out();
    for raw in &p.positional {
        let path = PathBuf::from(raw);
        let md = match fs::metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("{}: {}", path.display(), e);
                continue;
            }
        };
        let kind = if md.is_dir() { "directory" } else if md.is_file() { "file" } else { "other" };
        writeln!(out, "Path:     {}", path.display()).unwrap();
        writeln!(out, "Type:     {}", kind).unwrap();
        writeln!(out, "Size:     {} ({} bytes)", fmt::human_bytes(md.len()), md.len()).unwrap();
        if let Ok(t) = md.modified() {
            writeln!(out, "Modified: {}", fmt::format_time(t)).unwrap();
        }
        if let Ok(t) = md.accessed() {
            writeln!(out, "Accessed: {}", fmt::format_time(t)).unwrap();
        }
        if let Ok(t) = md.created() {
            writeln!(out, "Created:  {}", fmt::format_time(t)).unwrap();
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            writeln!(out, "Mode:     {:04o}", md.permissions().mode() & 0o7777).unwrap();
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            writeln!(out, "Attrs:    0x{:08x}", md.file_attributes()).unwrap();
        }
        writeln!(out).unwrap();
    }
}
