//! Fast replacement for `type`. Large-buffer dump, optional line numbers.

use std::io::Write;
use std::path::PathBuf;
use swiftcore::{args, fastio, scan};

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &[], &['n', 'h']);
    if p.has('h') || p.positional.is_empty() {
        eprintln!("usage: ftype [-n number-lines] <file>...");
        std::process::exit(2);
    }
    let mut out = fastio::out();
    for raw in &p.positional {
        let path = PathBuf::from(raw);
        if p.has('n') {
            let mut i = 0usize;
            if let Err(e) = scan::for_each_line(&path, |line| {
                i += 1;
                let _ = writeln!(out, "{:>8}  {}", i, String::from_utf8_lossy(line));
            }) {
                eprintln!("{}: {}", path.display(), e);
            }
        } else if let Err(e) = fastio::dump_file(&path, &mut out) {
            eprintln!("{}: {}", path.display(), e);
        }
    }
}
