//! Unix-style listing with type markers, sorted, one column per line.

use std::io::Write;
use std::path::PathBuf;
use swiftcore::{args, fastio, fmt, walk};

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &[], &['a', 'r', 's', 'h']);
    if p.has('h') || p.positional.is_empty() {
        eprintln!("usage: fls [-a] [-r] [-s size] <path>...");
        std::process::exit(2);
    }
    let roots: Vec<PathBuf> = p.positional.iter().map(PathBuf::from).collect();
    let mut opts = walk::WalkOpts::default();
    opts.hidden = p.has('a');
    opts.recursive = p.has('r');
    let mut entries = walk::walk(&roots, &opts);
    entries.sort_by(|a, b| a.path.cmp(&b.path));

    let size_w = entries
        .iter()
        .map(|e| fmt::human_bytes(e.len).len())
        .max()
        .unwrap_or(4);
    let mut out = fastio::out();
    for e in &entries {
        let kind = if e.is_dir {
            'd'
        } else if e.is_file {
            '-'
        } else {
            'l'
        };
        let name = e.path.display().to_string();
        if p.has('s') {
            writeln!(
                out,
                "{} {} {}",
                kind,
                fmt::pad_left(&fmt::human_bytes(e.len), size_w),
                name
            )
            .unwrap();
        } else {
            writeln!(out, "{} {}", kind, name).unwrap();
        }
    }
}
