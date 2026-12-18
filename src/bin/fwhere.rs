//! PATH lookup. Mirrors Windows `where` and adds PATHEXT handling.

use std::env;
use std::io::Write;
use std::path::PathBuf;
use swiftcore::{args, fastio};

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &[], &['a', 'h']);
    if p.has('h') || p.positional.is_empty() {
        eprintln!("usage: fwhere [-a all matches] <name>...");
        std::process::exit(2);
    }
    let all = p.has('a');
    let path = env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<PathBuf> = env::split_paths(&path).collect();

    let mut extensions: Vec<String> = vec![String::new()];
    if cfg!(windows) {
        if let Ok(ext) = env::var("PATHEXT") {
            for e in ext.split(';') {
                if !e.is_empty() {
                    extensions.push(e.to_string());
                }
            }
        } else {
            extensions.extend(["EXE", "BAT", "CMD", "COM"].iter().map(|e| format!(".{}", e)));
        }
    }

    let mut out = fastio::out();
    for name in &p.positional {
        let mut found = 0usize;
        for dir in &dirs {
            for ext in &extensions {
                let candidate = if name.contains('.') {
                    dir.join(name)
                } else {
                    dir.join(format!("{}{}", name, ext))
                };
                if candidate.is_file() {
                    writeln!(out, "{}", candidate.display()).unwrap();
                    found += 1;
                    if !all {
                        break;
                    }
                }
            }
            if found > 0 && !all {
                break;
            }
        }
        if found == 0 {
            eprintln!("{}: not found", name);
        }
    }
}
