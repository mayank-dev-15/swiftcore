//! Tree view from the parallel walker.

use std::io::Write;
use std::path::PathBuf;
use swiftcore::{args, fastio, walk};

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &[], &['a', 'h']);
    if p.has('h') || p.positional.is_empty() {
        eprintln!("usage: ftree [-a hidden] <path>...");
        std::process::exit(2);
    }
    let roots: Vec<PathBuf> = p.positional.iter().map(PathBuf::from).collect();
    let mut opts = walk::WalkOpts::default();
    opts.recursive = true;
    opts.hidden = p.has('a');
    let entries = walk::walk(&roots, &opts);

    let mut out = fastio::out();
    for root in &roots {
        writeln!(out, "{}", root.display()).unwrap();
        let base = root.components().count();
        let mut local: Vec<_> = entries
            .iter()
            .filter(|e| e.path.starts_with(root) && e.path.as_path() != root.as_path())
            .collect();
        local.sort_by(|a, b| a.path.cmp(&b.path));
        for (i, e) in local.iter().enumerate() {
            let depth = e.path.components().count().saturating_sub(base + 1);
            let mut prefix = String::new();
            for _ in 0..depth {
                prefix.push_str("│  ");
            }
            let next_depth = local
                .get(i + 1)
                .map(|n| n.path.components().count().saturating_sub(base + 1));
            let is_last = next_depth.map_or(true, |d| d != depth);
            let branch = if is_last { "└─ " } else { "├─ " };
            writeln!(out, "{}{}{}", prefix, branch, e.path.file_name().unwrap().to_string_lossy()).unwrap();
        }
    }
}
