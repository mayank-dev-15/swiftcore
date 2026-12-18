//! Streaming file hashes: sha256 (default), crc32, fnv1a64.

use rayon::prelude::*;
use std::fs::File;
use std::io::{Read, Write};
use std::path::PathBuf;
use swiftcore::{args, fastio, hash, walk};

fn digest(path: &PathBuf, algo: &str) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let mut hasher = hash::StreamHash::new(algo);
    let mut buf = vec![0u8; fastio::BUF];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("{}: {}", path.display(), e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finish_hex())
}

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &["algo"], &['r', 'h']);
    if p.has('h') || p.positional.is_empty() {
        eprintln!("usage: fhash [--algo sha256|crc32|fnv1a] [-r] <path>...");
        std::process::exit(2);
    }
    let algo = p.opt("algo").unwrap_or("sha256");
    let roots: Vec<PathBuf> = p.positional.iter().map(PathBuf::from).collect();
    let mut opts = walk::WalkOpts::default();
    opts.recursive = p.has('r');
    opts.only_files = true;
    opts.recursive = opts.recursive || roots.iter().any(|r| r.is_dir());
    let files: Vec<PathBuf> = walk::walk(&roots, &opts)
        .into_iter()
        .filter(|e| e.is_file)
        .map(|e| e.path)
        .collect();

    let results: Vec<(PathBuf, Result<String, String>)> = files
        .par_iter()
        .map(|f| (f.clone(), digest(f, algo)))
        .collect();

    let path_w = results.iter().map(|r| r.0.display().to_string().len()).max().unwrap_or(4);
    let mut out = fastio::out();
    for (path, result) in results {
        match result {
            Ok(h) => writeln!(out, "{}  {}", h, swiftcore::fmt::pad(&path.display().to_string(), path_w)).unwrap(),
            Err(e) => eprintln!("{}", e),
        }
    }
}
