//! Memory-mapped, literal and line-oriented file scanning.

use memmap2::MmapOptions;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};
use std::path::Path;

/// True when the file contains `needle`. Uses mmap where the OS allows it,
/// then a large overlapping buffered read as fallback.
pub fn contains(path: &Path, needle: &[u8]) -> io::Result<bool> {
    if needle.is_empty() {
        return Ok(true);
    }
    let file = File::open(path)?;
    if file.metadata()?.len() == 0 {
        return Ok(false);
    }

    if let Ok(map) = unsafe { MmapOptions::new().map(&file) } {
        return Ok(memchr::memmem::find(&map, needle).is_some());
    }

    let mut reader = BufReader::with_capacity(1024 * 1024, file);
    let mut buf = vec![0u8; 1024 * 1024 + needle.len()];
    let mut held = 0usize;
    loop {
        let n = reader.read(&mut buf[held..])?;
        if n == 0 {
            return Ok(false);
        }
        let window = &buf[..held + n];
        if memchr::memmem::find(window, needle).is_some() {
            return Ok(true);
        }
        let end = window.len();
        held = needle.len().saturating_sub(1).min(end);
        buf.copy_within(end - held..end, 0);
    }
}

/// Visit every line without allocating per line on the mmap path.
pub fn for_each_line<F: FnMut(&[u8])>(path: &Path, mut visit: F) -> io::Result<()> {
    let file = File::open(path)?;
    if file.metadata()?.len() == 0 {
        return Ok(());
    }

    if let Ok(map) = unsafe { MmapOptions::new().map(&file) } {
        let mut start = 0usize;
        for (i, &b) in map.iter().enumerate() {
            if b == b'\n' {
                let mut end = i;
                if end > start && map[end - 1] == b'\r' {
                    end -= 1;
                }
                visit(&map[start..end]);
                start = i + 1;
            }
        }
        if start < map.len() {
            let mut end = map.len();
            if end > start && map[end - 1] == b'\r' {
                end -= 1;
            }
            visit(&map[start..end]);
        }
        return Ok(());
    }

    let mut reader = BufReader::with_capacity(1024 * 1024, file);
    let mut line = Vec::with_capacity(256);
    loop {
        line.clear();
        let n = reader.read_until(b'\n', &mut line)?;
        if n == 0 {
            break;
        }
        if line.last() == Some(&b'\n') {
            line.pop();
        }
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        visit(&line);
    }
    Ok(())
}

/// Count lines, words and bytes in one pass.
pub fn counts(path: &Path) -> io::Result<(u64, u64, u64)> {
    let mut file = File::open(path)?;
    let mut buf = [0u8; 1024 * 1024];
    let mut lines = 0u64;
    let mut words = 0u64;
    let mut bytes = 0u64;
    let mut in_word = false;
    let mut saw_newline = false;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        for &b in &buf[..n] {
            saw_newline = b == b'\n';
            match b {
                b'\n' => {
                    lines += 1;
                    in_word = false;
                }
                b' ' | b'\t' | b'\r' | 0x0b | 0x0c => in_word = false,
                _ => {
                    if !in_word {
                        words += 1;
                        in_word = true;
                    }
                }
            }
        }
    }
    if bytes > 0 && !saw_newline {
        lines += 1;
    }
    Ok((lines, words, bytes))
}
