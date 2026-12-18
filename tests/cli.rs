//! End-to-end checks for the SwiftCore executables.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn scratch() -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "swiftcore-test-{}-{}",
        std::process::id(),
        n
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn bin(name: &str) -> &'static str {
    match name {
        "fcopy" => env!("CARGO_BIN_EXE_fcopy"),
        "fmove" => env!("CARGO_BIN_EXE_fmove"),
        "ffind" => env!("CARGO_BIN_EXE_ffind"),
        "fgrep" => env!("CARGO_BIN_EXE_fgrep"),
        "fhash" => env!("CARGO_BIN_EXE_fhash"),
        "fdel" => env!("CARGO_BIN_EXE_fdel"),
        "ftree" => env!("CARGO_BIN_EXE_ftree"),
        other => panic!("unknown binary {}", other),
    }
}

fn run(name: &str, args: &[&str], cwd: &Path) -> std::process::Output {
    Command::new(bin(name))
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap()
}

fn seed_tree(root: &Path) -> u64 {
    let mut total = 0u64;
    for (folder, name, body) in [
        ("a", "alpha.txt", "alpha swiftcore marker\n"),
        ("a/b", "beta.txt", "beta lines\nsecond\n"),
        ("c", "gamma.bin", "gamma swiftcore marker\n"),
    ] {
        let dir = root.join(folder);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(name), body).unwrap();
        total += body.len() as u64;
    }
    total
}

#[test]
fn copy_preserves_every_byte() {
    let root = scratch();
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    let total = seed_tree(&src);
    let dst = root.join("dst");
    fs::create_dir_all(&dst).unwrap();

    let out = run("fcopy", &["-r", src.to_str().unwrap(), dst.to_str().unwrap()], &root);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));

    let copied = dst.join("src");
    let mut sum = 0u64;
    for entry in walk(&copied) {
        if entry.is_file() {
            sum += fs::metadata(&entry).unwrap().len();
        }
    }
    assert_eq!(sum, total);
    assert_eq!(fs::read(copied.join("a/b/beta.txt")).unwrap(), b"beta lines\nsecond\n");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn move_removes_source_and_keeps_content() {
    let root = scratch();
    let src = root.join("one.txt");
    fs::write(&src, b"move me intact").unwrap();
    let dst = root.join("sub/two.txt");

    let out = run("fmove", &[src.to_str().unwrap(), dst.to_str().unwrap()], &root);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(!src.exists());
    assert_eq!(fs::read(&dst).unwrap(), b"move me intact");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn find_walks_nested_directories() {
    let root = scratch();
    seed_tree(&root);
    let out = run("ffind", &["beta", root.to_str().unwrap()], &root);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("beta.txt"), "{}", text);
    assert!(!text.contains("alpha.txt"), "{}", text);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn grep_reports_marker_lines() {
    let root = scratch();
    seed_tree(&root);
    let out = run("fgrep", &["-rl", "swiftcore marker", root.to_str().unwrap()], &root);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("alpha.txt"), "{}", text);
    assert!(text.contains("gamma.bin"), "{}", text);
    assert!(!text.contains("beta.txt"), "{}", text);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn hash_matches_known_sha256() {
    let root = scratch();
    let file = root.join("sample.txt");
    fs::write(&file, b"abc").unwrap();
    let out = run("fhash", &["--algo", "sha256", file.to_str().unwrap()], &root);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.starts_with("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
        "{}",
        text
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn delete_without_recursive_refuses_directory() {
    let root = scratch();
    let dir = root.join("keep");
    fs::create_dir_all(dir.join("inner")).unwrap();
    fs::write(dir.join("inner/f.txt"), b"x").unwrap();

    let out = run("fdel", &[dir.to_str().unwrap()], &root);
    assert!(!out.status.success());
    assert!(dir.exists());

    let out = run("fdel", &["-r", dir.to_str().unwrap()], &root);
    assert!(out.status.success());
    assert!(!dir.exists());
    let _ = fs::remove_dir_all(&root);
}

fn walk(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if let Ok(read) = fs::read_dir(&dir) {
            for item in read.flatten() {
                let path = item.path();
                if path.is_dir() {
                    stack.push(path.clone());
                }
                out.push(path);
            }
        }
    }
    out
}
