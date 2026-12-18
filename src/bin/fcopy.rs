//! Parallel replacement for `copy` / `xcopy`. Large buffers, work-stealing
//! across files, directories mirrored in a first pass.

use rayon::prelude::*;
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use swiftcore::{args, fastio, fmt, paths, walk};

struct Job {
    src: PathBuf,
    dst: PathBuf,
    is_dir: bool,
}

fn expand(src: &Path, dest: &Path, dest_is_dir: bool, recursive: bool, jobs: &mut Vec<Job>) -> Result<(), String> {
    let md = fs::metadata(src).map_err(|e| format!("{}: {}", src.display(), e))?;
    let target = if dest_is_dir {
        dest.join(src.file_name().unwrap_or_default())
    } else {
        dest.to_path_buf()
    };
    if paths::is_inside(src, &target) {
        return Err(format!(
            "{}: destination {} is inside the source",
            src.display(),
            target.display()
        ));
    }
    if md.is_file() {
        jobs.push(Job { src: src.to_path_buf(), dst: target, is_dir: false });
        return Ok(());
    }
    if !md.is_dir() {
        return Err(format!("{}: unsupported file type", src.display()));
    }
    if !recursive {
        return Err(format!("{}: is a directory (use -r)", src.display()));
    }
    jobs.push(Job { src: src.to_path_buf(), dst: target.clone(), is_dir: true });
    let mut opts = walk::WalkOpts::default();
    opts.recursive = true;
    opts.hidden = true;
    for e in walk::walk(&[src.to_path_buf()], &opts) {
        if e.path == src {
            continue;
        }
        let rel = e.path.strip_prefix(src).map_err(|e| e.to_string())?.to_path_buf();
        jobs.push(Job { src: e.path, dst: target.join(rel), is_dir: e.is_dir });
    }
    Ok(())
}

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &[], &['o', 'r', 'v', 'h']);
    if p.has('h') || p.positional.len() < 2 {
        eprintln!("usage: fcopy [-o overwrite] [-r recursive] [-v] <source>... <dest>");
        std::process::exit(2);
    }
    let dest = PathBuf::from(p.positional.last().unwrap());
    let sources = &p.positional[..p.positional.len() - 1];
    let dest_is_dir = dest.is_dir();
    if !dest_is_dir && sources.len() > 1 {
        eprintln!("fcopy: {}: destination must be an existing directory for multiple sources", dest.display());
        std::process::exit(1);
    }

    let mut jobs = Vec::new();
    let mut errors = false;
    for src in sources {
        if let Err(e) = expand(Path::new(src), &dest, dest_is_dir, p.has('r'), &mut jobs) {
            eprintln!("fcopy: {}", e);
            errors = true;
        }
    }
    if errors {
        std::process::exit(1);
    }

    let mut seen = HashSet::new();
    for job in &jobs {
        if !seen.insert(job.dst.clone()) {
            eprintln!("fcopy: duplicate destination {}", job.dst.display());
            std::process::exit(1);
        }
    }

    for job in jobs.iter().filter(|j| j.is_dir) {
        if let Err(e) = fs::create_dir_all(&job.dst) {
            eprintln!("fcopy: {}: {}", job.dst.display(), e);
            std::process::exit(1);
        }
    }

    let overwrite = p.has('o');
    let verbose = p.has('v');
    let results: Vec<(PathBuf, Result<u64, String>)> = jobs
        .par_iter()
        .filter(|j| !j.is_dir)
        .map(|j| {
            let r = fastio::copy_file(&j.src, &j.dst, overwrite)
                .map_err(|e| format!("{}: {}", j.src.display(), e));
            (j.src.clone(), r)
        })
        .collect();

    let mut out = fastio::out();
    let total = results.len();
    let mut total_bytes = 0u64;
    let mut failed = 0usize;
    for (src, result) in results {
        match result {
            Ok(n) => {
                total_bytes += n;
                if verbose {
                    writeln!(out, "{} -> {}", src.display(), fmt::human_bytes(n)).unwrap();
                }
            }
            Err(e) => {
                failed += 1;
                eprintln!("{}", e);
            }
        }
    }
    writeln!(
        out,
        "copied {} file(s), {}, {} failed",
        total - failed,
        fmt::human_bytes(total_bytes),
        failed
    )
    .unwrap();
    if failed > 0 {
        std::process::exit(1);
    }
}
