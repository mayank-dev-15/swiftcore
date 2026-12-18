//! Disk usage by directory, parallel walk, sorted descending.

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use swiftcore::{args, fastio, fmt, walk};

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &["top"], &['a', 'h']);
    if p.has('h') || p.positional.is_empty() {
        eprintln!("usage: fdu [--top N] [-a hidden] <path>...");
        std::process::exit(2);
    }
    let top: usize = p.opt("top").and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);
    let roots: Vec<PathBuf> = p.positional.iter().map(PathBuf::from).collect();
    let mut opts = walk::WalkOpts::default();
    opts.recursive = true;
    opts.hidden = p.has('a');
    opts.only_files = true;
    let entries = walk::walk(&roots, &opts);

    let mut totals: HashMap<PathBuf, u64> = HashMap::new();
    let mut files: HashMap<PathBuf, u64> = HashMap::new();
    for e in &entries {
        if !e.is_file {
            continue;
        }
        if let Some(parent) = e.path.parent() {
            *totals.entry(parent.to_path_buf()).or_insert(0) += e.len;
            *files.entry(parent.to_path_buf()).or_insert(0) += 1;
        }
    }

    let mut rows: Vec<(PathBuf, u64, u64)> = totals
        .into_iter()
        .map(|(dir, bytes)| {
            let count = files.get(&dir).copied().unwrap_or(0);
            (dir, bytes, count)
        })
        .collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1));
    rows.truncate(top);

    let path_w = rows.iter().map(|r| r.0.display().to_string().len()).max().unwrap_or(4);
    let mut out = fastio::out();
    writeln!(out, "{}", fmt::pad("Directory", path_w.max(9))).unwrap();
    for (dir, bytes, count) in rows {
        writeln!(
            out,
            "{}  {:>10}  {:>7} files",
            fmt::pad(&dir.display().to_string(), path_w),
            fmt::human_bytes(bytes),
            count
        )
        .unwrap();
    }
    let total: u64 = entries.iter().filter(|e| e.is_file).map(|e| e.len).sum();
    writeln!(out, "\ntotal: {}", fmt::human_bytes(total)).unwrap();
}
