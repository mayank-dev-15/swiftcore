//! Parallel directory traversal. The first level is read serially, then
//! subdirectories are dispatched to the rayon work-stealing pool.

use crate::platform;
use rayon::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_file: bool,
    pub len: u64,
    pub modified: Option<SystemTime>,
}

#[derive(Clone, Debug)]
pub struct WalkOpts {
    pub recursive: bool,
    pub hidden: bool,
    pub max_depth: usize,
    pub only_dirs: bool,
    pub only_files: bool,
    pub follow_links: bool,
}

impl Default for WalkOpts {
    fn default() -> Self {
        Self {
            recursive: false,
            hidden: true,
            max_depth: usize::MAX,
            only_dirs: false,
            only_files: false,
            follow_links: false,
        }
    }
}

fn entry_from(path: PathBuf, md: &fs::Metadata) -> Entry {
    Entry {
        is_dir: md.is_dir(),
        is_file: md.is_file(),
        len: md.len(),
        modified: md.modified().ok(),
        path,
    }
}

fn walk_dir(dir: &Path, depth: usize, opts: &WalkOpts, ancestors: &[PathBuf], out: &mut Vec<Entry>) {
    let read = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    let mut subdirs = Vec::new();

    for item in read.flatten() {
        let name = item.file_name();
        let text = name.to_string_lossy();
        let md = match if opts.follow_links { fs::metadata(item.path()) } else { item.metadata() } {
            Ok(m) => m,
            Err(_) => continue,
        };

        let hidden = !opts.hidden && (text.starts_with('.') || platform::is_hidden(&md));
        if hidden {
            continue;
        }

        let is_dir = md.is_dir();
        let is_file = md.is_file();
        if !is_dir && !is_file && !opts.follow_links {
            continue;
        }
        if (!opts.only_dirs || is_dir) && (!opts.only_files || is_file) {
            out.push(entry_from(item.path(), &md));
        }

        if opts.recursive && is_dir && depth < opts.max_depth {
            subdirs.push(item.path());
        }
    }

    if !subdirs.is_empty() {
        let chunks: Vec<Vec<Entry>> = subdirs
            .par_iter()
            .map(|d| {
                let mut v = Vec::new();
                if let Ok(real) = fs::canonicalize(d) {
                    if !ancestors.contains(&real) {
                        let mut lineage = ancestors.to_vec();
                        lineage.push(real);
                        walk_dir(d, depth + 1, opts, &lineage, &mut v);
                    }
                }
                v
            })
            .collect();
        for chunk in chunks {
            out.extend(chunk);
        }
    }
}

pub fn walk(roots: &[PathBuf], opts: &WalkOpts) -> Vec<Entry> {
    let mut out = Vec::new();
    for root in roots {
        match if opts.follow_links { fs::metadata(root) } else { fs::symlink_metadata(root) } {
            Ok(md) if md.is_file() => {
                if !opts.only_dirs { out.push(entry_from(root.clone(), &md)); }
            }
            Ok(md) if md.is_dir() => {
                if !opts.only_files { out.push(entry_from(root.clone(), &md)); }
                let ancestors = fs::canonicalize(root).into_iter().collect::<Vec<_>>();
                walk_dir(root, 0, opts, &ancestors, &mut out);
            }
            _ => continue,
        }
    }
    out
}

/// First symbolic link found under `root` (root excluded), if any.
pub fn find_symlink(root: &Path) -> Option<PathBuf> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let read = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        for item in read.flatten() {
            let path = item.path();
            match fs::symlink_metadata(&path) {
                Ok(md) if md.file_type().is_symlink() => return Some(path),
                Ok(md) if md.is_dir() => stack.push(path),
                _ => {}
            }
        }
    }
    None
}
