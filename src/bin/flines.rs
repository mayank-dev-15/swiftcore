//! Line, word and byte counts in one pass, parallel over files.

use rayon::prelude::*;
use std::io::Write;
use std::path::PathBuf;
use swiftcore::{args, fastio, fmt, scan, walk};

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &[], &['r', 'h']);
    if p.has('h') || p.positional.is_empty() {
        eprintln!("usage: flines [-r] <path>...");
        std::process::exit(2);
    }
    let roots: Vec<PathBuf> = p.positional.iter().map(PathBuf::from).collect();
    let mut opts = walk::WalkOpts::default();
    opts.recursive = p.has('r') || roots.iter().any(|r| r.is_dir());
    opts.only_files = true;
    let files: Vec<PathBuf> = walk::walk(&roots, &opts)
        .into_iter()
        .filter(|e| e.is_file)
        .map(|e| e.path)
        .collect();

    let rows: Vec<(PathBuf, Result<(u64, u64, u64), String>)> = files
        .par_iter()
        .map(|f| {
            let r = scan::counts(f).map_err(|e| format!("{}: {}", f.display(), e));
            (f.clone(), r)
        })
        .collect();

    let mut out = fastio::out();
    writeln!(out, "{:>10} {:>10} {:>12}  {}", "lines", "words", "bytes", "file").unwrap();
    let mut tl = 0u64;
    let mut tw = 0u64;
    let mut tb = 0u64;
    for (path, result) in rows {
        match result {
            Ok((l, w, b)) => {
                tl += l;
                tw += w;
                tb += b;
                writeln!(out, "{:>10} {:>10} {:>12}  {}", l, w, fmt::human_bytes(b), path.display()).unwrap();
            }
            Err(e) => eprintln!("{}", e),
        }
    }
    writeln!(out, "{:>10} {:>10} {:>12}  total", tl, tw, fmt::human_bytes(tb)).unwrap();
}
