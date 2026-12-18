//! Parallel replacement for `move`. Same-volume renames first, copy+delete
//! as fallback. Never overwrites an existing destination.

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
    let lmd = fs::symlink_metadata(src).map_err(|e| format!("{}: {}", src.display(), e))?;
    if lmd.file_type().is_symlink() {
        return Err(format!("{}: symbolic link (refusing to move)", src.display()));
    }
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
    if target.exists() {
        return Err(format!("{}: destination already exists", target.display()));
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
    if let Some(link) = walk::find_symlink(src) {
        return Err(format!("{}: symbolic link (refusing to move)", link.display()));
    }
    jobs.push(Job { src: src.to_path_buf(), dst: target.clone(), is_dir: true });
    let mut opts = walk::WalkOpts::default();
    opts.recursive = true;
    opts.hidden = true;
    for e in walk::walk(&[src.to_path_buf()], &opts) {
        if e.path == src {
            continue;
        }
        if fs::symlink_metadata(&e.path).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
            return Err(format!("{}: symbolic link (refusing to move)", e.path.display()));
        }
        let rel = e.path.strip_prefix(src).map_err(|e| e.to_string())?.to_path_buf();
        let dst = target.join(rel);
        if dst.exists() {
            return Err(format!("{}: destination already exists", dst.display()));
        }
        jobs.push(Job { src: e.path, dst, is_dir: e.is_dir });
    }
    Ok(())
}

fn move_one(job: &Job) -> Result<u64, String> {
    if let Some(parent) = job.dst.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let len = fs::metadata(&job.src).map(|m| m.len()).unwrap_or(0);
    if fs::rename(&job.src, &job.dst).is_ok() {
        return Ok(len);
    }
    let n = fastio::copy_file(&job.src, &job.dst, false).map_err(|e| e.to_string())?;
    fs::remove_file(&job.src).map_err(|e| e.to_string())?;
    Ok(n)
}

fn main() {
    let av: Vec<String> = std::env::args().skip(1).collect();
    let p = args::parse(av, &[], &['r', 'v', 'h']);
    if p.has('h') || p.positional.len() < 2 {
        eprintln!("usage: fmove [-r recursive] [-v] <source>... <dest>");
        std::process::exit(2);
    }
    let dest = PathBuf::from(p.positional.last().unwrap());
    let sources = &p.positional[..p.positional.len() - 1];
    let dest_is_dir = dest.is_dir();
    if !dest_is_dir && sources.len() > 1 {
        eprintln!("fmove: {}: destination must be an existing directory for multiple sources", dest.display());
        std::process::exit(1);
    }

    let mut jobs = Vec::new();
    let mut errors = false;
    for src in sources {
        if let Err(e) = expand(Path::new(src), &dest, dest_is_dir, p.has('r'), &mut jobs) {
            eprintln!("fmove: {}", e);
            errors = true;
        }
    }
    if errors {
        std::process::exit(1);
    }

    let mut seen = HashSet::new();
    for job in &jobs {
        if !seen.insert(job.dst.clone()) {
            eprintln!("fmove: duplicate destination {}", job.dst.display());
            std::process::exit(1);
        }
    }

    for job in jobs.iter().filter(|j| j.is_dir) {
        if let Err(e) = fs::create_dir_all(&job.dst) {
            eprintln!("fmove: {}: {}", job.dst.display(), e);
            std::process::exit(1);
        }
    }

    let files: Vec<&Job> = jobs.iter().filter(|j| !j.is_dir).collect();
    let results: Vec<(PathBuf, Result<u64, String>)> = files
        .par_iter()
        .map(|j| {
            let r = move_one(j);
            (j.src.clone(), r)
        })
        .collect();

    let mut out = fastio::out();
    let total = results.len();
    let mut moved_bytes = 0u64;
    let mut failed = 0usize;
    for (src, result) in results {
        match result {
            Ok(n) => {
                moved_bytes += n;
                if p.has('v') {
                    writeln!(out, "{} -> {}", src.display(), fmt::human_bytes(n)).unwrap();
                }
            }
            Err(e) => {
                failed += 1;
                eprintln!("{}", e);
            }
        }
    }

    if failed == 0 {
        let mut dirs: Vec<&Job> = jobs.iter().filter(|j| j.is_dir).collect();
        dirs.sort_by_key(|j| std::cmp::Reverse(j.src.components().count()));
        for job in dirs {
            // Only empty source directories are pruned; anything left stays.
            let _ = fs::remove_dir(&job.src);
        }
    }

    writeln!(out, "moved {} file(s), {}, {} failed", total - failed, fmt::human_bytes(moved_bytes), failed).unwrap();
    if failed > 0 {
        std::process::exit(1);
    }
}
