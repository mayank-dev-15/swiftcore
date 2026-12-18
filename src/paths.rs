//! Path comparison helpers that work for paths that do not exist yet.

use std::path::{Path, PathBuf};

/// Resolve a path against the filesystem as far as it exists, appending the
/// non-existent remainder. Falls back to the input when nothing resolves.
pub fn absolute(path: &Path) -> PathBuf {
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = path.to_path_buf();
    loop {
        if cur.exists() {
            let mut base = cur.canonicalize().unwrap_or(cur);
            for part in rest.iter().rev() {
                base.push(part);
            }
            return base;
        }
        match (cur.file_name().map(|n| n.to_owned()), cur.parent()) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                cur = parent.to_path_buf();
            }
            _ => return path.to_path_buf(),
        }
    }
}

/// True when `dst` is `src` itself or lies beneath it.
pub fn is_inside(src: &Path, dst: &Path) -> bool {
    absolute(dst).starts_with(absolute(src))
}
