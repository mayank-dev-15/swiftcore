//! Small argument parser. Accepts both `-s` and Windows-style `/s`.

use std::collections::{HashMap, HashSet};

#[derive(Debug, Default)]
pub struct Parsed {
    pub flags: HashSet<char>,
    pub opts: HashMap<String, String>,
    pub positional: Vec<String>,
}

impl Parsed {
    pub fn has(&self, c: char) -> bool {
        self.flags.contains(&c)
    }
    pub fn opt(&self, key: &str) -> Option<&str> {
        self.opts.get(key).map(String::as_str)
    }
    pub fn any_flag(&self, cs: &[char]) -> bool {
        cs.iter().any(|c| self.flags.contains(c))
    }
}

/// `value_opts` are long names that consume the next token.
/// `flags` are single letters that toggle.
pub fn parse(av: Vec<String>, value_opts: &[&str], flags: &[char]) -> Parsed {
    let mut p = Parsed::default();
    let mut i = 0usize;
    let mut literal = false;

    while i < av.len() {
        let a = &av[i];
        if literal {
            p.positional.push(a.clone());
            i += 1;
            continue;
        }
        if a == "--" {
            literal = true;
            i += 1;
            continue;
        }

        if let Some(key) = a.strip_prefix("--") {
            if let Some((k, v)) = key.split_once('=') {
                if value_opts.contains(&k) {
                    p.opts.insert(k.to_string(), v.to_string());
                } else {
                    p.opts.insert(k.to_string(), "true".to_string());
                }
            } else if value_opts.contains(&key) {
                if i + 1 < av.len() {
                    p.opts.insert(key.to_string(), av[i + 1].clone());
                    i += 1;
                }
            } else {
                p.opts.insert(key.to_string(), "true".to_string());
            }
        } else if a.starts_with('-') && value_opts.contains(&&a[1..]) {
            if i + 1 < av.len() {
                p.opts.insert(a[1..].to_string(), av[i + 1].clone());
                i += 1;
            }
        } else if a.starts_with('-') && a.len() > 1 {
            for c in a[1..].chars() {
                if flags.contains(&c) {
                    p.flags.insert(c);
                } else {
                    p.opts.insert(c.to_string(), "true".to_string());
                }
            }
        } else if cfg!(windows) && a.starts_with('/') && a.len() > 1
            && a[1..].chars().all(|c| flags.contains(&c)) {
            for c in a[1..].chars() {
                if flags.contains(&c) {
                    p.flags.insert(c);
                } else {
                    p.opts.insert(c.to_string(), "true".to_string());
                }
            }
        } else {
            p.positional.push(a.clone());
        }
        i += 1;
    }
    p
}

/// Expand a positional that may be a Windows drive-relative path.
pub fn normalize_path(s: &str) -> String {
    if cfg!(windows) { s.replace('\\', "/") } else { s.to_string() }
}
