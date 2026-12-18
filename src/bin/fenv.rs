//! Fast environment dump, sorted, with optional prefix filter.

use std::env;
use std::io::Write;
use swiftcore::{args, fastio};

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &["prefix"], &['v', 'h']);
    if p.has('h') {
        eprintln!("usage: fenv [--prefix TEXT] [-v values-only]");
        std::process::exit(2);
    }
    let prefix = p.opt("prefix").unwrap_or("").to_lowercase();
    let mut vars: Vec<(String, String)> = env::vars()
        .filter(|(k, _)| k.to_lowercase().starts_with(&prefix))
        .collect();
    vars.sort_by(|a, b| a.0.cmp(&b.0));
    let key_w = vars.iter().map(|v| v.0.len()).max().unwrap_or(4).max(4);

    let mut out = fastio::out();
    for (key, value) in vars {
        if p.has('v') {
            writeln!(out, "{}", value).unwrap();
        } else {
            writeln!(out, "{}  {}", swiftcore::fmt::pad(&key, key_w), value).unwrap();
        }
    }
}
