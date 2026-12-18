//! Fast name finder. Substring or exact match, case-insensitive option.

use std::io::Write;
use std::path::PathBuf;
use swiftcore::{args, fastio, walk};

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &["path"], &['i', 'e', 'd', 'f', 'a', 'h']);
    if p.has('h') || p.positional.is_empty() {
        eprintln!("usage: ffind [-i ignore-case] [-e exact] [-d dirs] [-f files] [-a hidden] [--path root] <pattern> [root]...");
        std::process::exit(2);
    }

    let pattern = &p.positional[0];
    let needle = if p.has('i') {
        pattern.to_lowercase()
    } else {
        pattern.clone()
    };
    let mut roots: Vec<PathBuf> = if p.positional.len() > 1 {
        p.positional[1..].iter().map(PathBuf::from).collect()
    } else {
        vec![PathBuf::from(".")]
    };
    if let Some(root) = p.opt("path") {
        roots.push(PathBuf::from(root));
    }

    let mut opts = walk::WalkOpts::default();
    opts.recursive = true;
    opts.hidden = p.has('a');
    opts.only_dirs = p.has('d');
    opts.only_files = p.has('f');
    let entries = walk::walk(&roots, &opts);

    let mut out = fastio::out();
    for e in entries {
        if opts.only_dirs && !e.is_dir {
            continue;
        }
        if opts.only_files && !e.is_file {
            continue;
        }
        let name = e
            .path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let probe = if p.has('i') { name.to_lowercase() } else { name };
        let hit = if p.has('e') {
            probe == needle
        } else {
            probe.contains(&needle)
        };
        if hit {
            writeln!(out, "{}", e.path.display()).unwrap();
        }
    }
}
