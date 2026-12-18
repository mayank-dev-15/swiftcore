//! Fast literal content search. Memory-mapped lines, parallel over files,
//! output kept in path order.

use rayon::prelude::*;
use std::io::Write;
use std::path::PathBuf;
use swiftcore::{args, fastio, walk};

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &["e"], &['i', 'n', 'l', 'v', 'r', 'h']);
    let pattern = p
        .opt("e")
        .map(str::to_string)
        .or_else(|| p.positional.first().cloned());
    if p.has('h') || pattern.is_none() || p.positional.len() < 2 && p.opt("e").is_none() {
        eprintln!("usage: fgrep [-i] [-n] [-l] [-v] [-r] [-e pattern] <pattern> <path>...");
        std::process::exit(2);
    }
    let pattern = pattern.unwrap();
    let roots: Vec<PathBuf> = if p.opt("e").is_some() {
        p.positional.iter().map(PathBuf::from).collect()
    } else {
        p.positional[1..].iter().map(PathBuf::from).collect()
    };

    let mut opts = walk::WalkOpts::default();
    opts.recursive = p.has('r') || roots.iter().any(|r| r.is_dir());
    opts.only_files = true;
    let files: Vec<PathBuf> = walk::walk(&roots, &opts)
        .into_iter()
        .filter(|e| e.is_file)
        .map(|e| e.path)
        .collect();

    let needle = pattern.as_bytes().to_vec();
    let needle_lower = pattern.to_ascii_lowercase().into_bytes();
    let ci = p.has('i');
    let invert = p.has('v');
    let numbers = p.has('n');
    let names_only = p.has('l');

    let results: Vec<Vec<String>> = files
        .par_iter()
        .map(|path| {
            let mut hits = Vec::new();
            let mut want_name = false;
            let mut index = 0usize;
            let _ = swiftcore::scan::for_each_line(path, |line| {
                index += 1;
                let found = if ci {
                    let lower = line.to_ascii_lowercase();
                    memchr::memmem::find(&lower, &needle_lower).is_some()
                } else {
                    memchr::memmem::find(line, &needle).is_some()
                };
                if found != invert {
                    if names_only {
                        want_name = true;
                    } else {
                        let text = String::from_utf8_lossy(line);
                        if numbers {
                            hits.push(format!("{}:{}:{}", path.display(), index, text));
                        } else {
                            hits.push(format!("{}:{}", path.display(), text));
                        }
                    }
                }
            });
            if want_name {
                hits.push(path.display().to_string());
            }
            hits
        })
        .collect();

    let mut out = fastio::out();
    for group in results {
        for line in group {
            writeln!(out, "{}", line).unwrap();
        }
    }
}
