//! Kill by PID or by process name.

use std::io::Write;
use swiftcore::{args, fastio, platform};

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &["name"], &['f', 'h']);
    if p.has('h') || (p.positional.is_empty() && p.opt("name").is_none()) {
        eprintln!("usage: fkill [-f force] <pid>... | --name <substring>");
        std::process::exit(2);
    }

    let mut ids: Vec<u32> = p
        .positional
        .iter()
        .filter_map(|s| s.parse::<u32>().ok())
        .collect();
    if let Some(name) = p.opt("name") {
        let lower = name.to_lowercase();
        for proc in platform::processes() {
            if proc.name.to_lowercase().contains(&lower) {
                ids.push(proc.pid);
            }
        }
    }
    ids.sort_unstable();
    ids.dedup();

    let mut out = fastio::out();
    let mut ok = 0usize;
    for id in ids {
        match platform::kill(id, p.has('f')) {
            Ok(_) => {
                ok += 1;
                writeln!(out, "signaled {}", id).unwrap();
            }
            Err(e) => eprintln!("{}: {}", id, e),
        }
    }
    writeln!(out, "{} process(es) signaled", ok).unwrap();
}
