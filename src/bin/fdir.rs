//! Fast replacement for `dir`. Parallel walk, one buffered write.

use rayon::prelude::*;
use std::io::Write;
use std::path::PathBuf;
use swiftcore::{args, fastio, fmt, walk};

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &[], &['a', 's', 't', 'r', 'b', 'l', 'h']);
    if p.has('h') || p.positional.is_empty() {
        eprintln!("usage: fdir [-a hidden] [-s size] [-t time] [-r recursive] [-l long] [-b bare] <path>...");
        std::process::exit(2);
    }

    let roots: Vec<PathBuf> = p.positional.iter().map(PathBuf::from).collect();
    let mut opts = walk::WalkOpts::default();
    opts.recursive = p.has('r');
    opts.hidden = p.has('a');
    let mut entries = walk::walk(&roots, &opts);
    entries.sort_by(|a, b| a.path.cmp(&b.path));

    let size_on = p.has('s') || p.has('l');
    let time_on = p.has('t') || p.has('l');
    let bare = p.has('b');
    let name_w = if bare {
        0
    } else {
        entries
            .iter()
            .map(|e| e.path.display().to_string().len())
            .max()
            .unwrap_or(4)
            .max(4)
    };

    let lines: Vec<String> = entries
        .par_iter()
        .map(|e| {
            let mut line = String::new();
            if !bare {
                let mark = if e.is_dir { "<DIR>" } else { "     " };
                line.push_str(mark);
                line.push(' ');
                let name = e.path.display().to_string();
                line.push_str(&fmt::pad(&name, name_w));
            } else {
                line.push_str(&e.path.display().to_string());
            }
            if size_on {
                line.push(' ');
                line.push_str(&fmt::pad_left(&fmt::human_bytes(e.len), 10));
            }
            if time_on {
                line.push(' ');
                line.push_str(
                    &e.modified
                        .map(fmt::format_time)
                        .unwrap_or_else(|| "unknown".into()),
                );
            }
            line
        })
        .collect();

    let mut out = fastio::out();
    if !bare {
        let mut header = fmt::pad("Name", name_w);
        if size_on {
            header.push(' ');
            header.push_str(&fmt::pad_left("Size", 10));
        }
        if time_on {
            header.push_str("  Modified");
        }
        writeln!(out, "{}", header).unwrap();
        writeln!(out, "{}", "-".repeat(header.len())).unwrap();
    }
    for line in &lines {
        writeln!(out, "{}", line).unwrap();
    }

    let files = entries.iter().filter(|e| e.is_file).count();
    let dirs = entries.iter().filter(|e| e.is_dir).count();
    let bytes: u64 = entries.iter().filter(|e| e.is_file).map(|e| e.len).sum();
    writeln!(
        out,
        "\n{} file(s), {} dir(s), {}",
        files,
        dirs,
        fmt::human_bytes(bytes)
    )
    .unwrap();
}
