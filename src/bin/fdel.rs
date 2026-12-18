//! Parallel replacement for `del` / `rmdir`.

use rayon::prelude::*;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use swiftcore::{args, fastio, fmt};

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &[], &['r', 'f', 'v', 'h']);
    if p.has('h') || p.positional.is_empty() {
        eprintln!("usage: fdel [-r recursive] [-f force] [-v] <path>...");
        std::process::exit(2);
    }
    let targets: Vec<PathBuf> = p.positional.iter().map(PathBuf::from).collect();
    let verbose = p.has('v');

    let results: Vec<(PathBuf, Result<u64, String>)> = targets
        .par_iter()
        .map(|path| {
            let md = match fs::metadata(path) {
                Ok(m) => m,
                Err(e) => {
                    if p.has('f') {
                        return (path.clone(), Ok(0));
                    }
                    return (path.clone(), Err(format!("{}: {}", path.display(), e)));
                }
            };
            let size = if md.is_file() { md.len() } else { 0 };
            if md.is_dir() {
                if !p.has('r') {
                    return (
                        path.clone(),
                        Err(format!("{}: is a directory (use -r)", path.display())),
                    );
                }
                match fs::remove_dir_all(path) {
                    Ok(_) => (path.clone(), Ok(size)),
                    Err(e) => (path.clone(), Err(format!("{}: {}", path.display(), e))),
                }
            } else {
                match fs::remove_file(path) {
                    Ok(_) => (path.clone(), Ok(size)),
                    Err(e) => (path.clone(), Err(format!("{}: {}", path.display(), e))),
                }
            }
        })
        .collect();

    let mut out = fastio::out();
    let total = results.len();
    let mut removed_bytes = 0u64;
    let mut failed = 0usize;
    for (path, result) in results {
        match result {
            Ok(n) => {
                removed_bytes += n;
                if verbose {
                    writeln!(out, "removed {}", path.display()).unwrap();
                }
            }
            Err(e) => {
                failed += 1;
                eprintln!("{}", e);
            }
        }
    }
    writeln!(out, "removed {} target(s), {}, {} failed", total - failed, fmt::human_bytes(removed_bytes), failed).unwrap();
    if failed > 0 {
        std::process::exit(1);
    }
}
