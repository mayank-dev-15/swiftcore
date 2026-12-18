use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use swiftcore::{args, fastio, scan, walk};

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("swiftcore-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn path(&self, name: &str) -> PathBuf { self.0.join(name) }
    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}
fn run(bin: &str, flags: &[&str], paths: &[&Path]) -> std::process::Output {
    Command::new(bin).args(flags).args(paths).output().unwrap()
}

#[test]
fn copy_rejects_self_and_hardlink_without_truncation() {
    let t = Fixture::new();
    let src = t.write("original", b"irreplaceable");
    assert!(fastio::copy_file(&src, &src, true).is_err());
    let alias = t.path("alias");
    fs::hard_link(&src, &alias).unwrap();
    assert!(fastio::copy_file(&src, &alias, true).is_err());
    assert_eq!(fs::read(src).unwrap(), b"irreplaceable");
}

#[test]
fn copy_existing_destination_and_failed_publish_preserve_data() {
    let t = Fixture::new();
    let src = t.write("source", b"new");
    let dst = t.write("dest", b"old");
    assert!(fastio::copy_file(&src, &dst, false).is_err());
    assert_eq!(fs::read(&dst).unwrap(), b"old");
    let dir = t.path("directory");
    fs::create_dir(&dir).unwrap();
    assert!(fastio::copy_file(&src, &dir, true).is_err());
    assert_eq!(fs::read(&src).unwrap(), b"new");
    assert_eq!(fastio::copy_file(&src, &dst, true).unwrap(), 3);
    assert_eq!(fs::read(dst).unwrap(), b"new");
}

#[test]
fn copy_multiple_sources_and_duplicate_names() {
    let t = Fixture::new();
    let a = t.write("a/item", b"A");
    let b = t.write("b/item", b"B");
    let dst = t.path("out");
    fs::create_dir(&dst).unwrap();
    let result = run(env!("CARGO_BIN_EXE_fcopy"), &["-o"], &[&a, &b, &dst]);
    assert!(!result.status.success());
    assert!(!dst.join("item").exists());
    let c = t.write("other", b"C");
    assert!(run(env!("CARGO_BIN_EXE_fcopy"), &[], &[&a, &c, &dst]).status.success());
    assert_eq!(fs::read(dst.join("item")).unwrap(), b"A");
    assert_eq!(fs::read(dst.join("other")).unwrap(), b"C");
    assert!(!run(env!("CARGO_BIN_EXE_fcopy"), &[], &[&a, &c, &t.path("not-a-dir")]).status.success());
}

#[test]
fn failed_recursive_move_preserves_source_tree() {
    let t = Fixture::new();
    let source = t.write("source/deep/file", b"keep");
    t.write("out/source/deep/file", b"existing");
    let result = run(env!("CARGO_BIN_EXE_fmove"), &["-r"], &[&t.path("source"), &t.path("out")]);
    assert!(!result.status.success());
    assert_eq!(fs::read(source).unwrap(), b"keep");
    assert_eq!(fs::read(t.path("out/source/deep/file")).unwrap(), b"existing");
}

#[test]
fn recursive_move_transfers_files_and_empty_directories() {
    let t = Fixture::new();
    t.write("source/deep/file", b"payload");
    fs::create_dir_all(t.path("source/empty")).unwrap();
    let result = run(env!("CARGO_BIN_EXE_fmove"), &["-r"], &[&t.path("source"), &t.path("renamed")]);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    assert!(!t.path("source").exists());
    assert_eq!(fs::read(t.path("renamed/deep/file")).unwrap(), b"payload");
    assert!(t.path("renamed/empty").is_dir());
}

#[test]
fn destinations_inside_source_are_rejected() {
    let t = Fixture::new();
    t.write("source/file", b"keep");
    for bin in [env!("CARGO_BIN_EXE_fmove"), env!("CARGO_BIN_EXE_fcopy")] {
        assert!(!run(bin, &["-r"], &[&t.path("source"), &t.path("source/nested")]).status.success());
        assert_eq!(fs::read(t.path("source/file")).unwrap(), b"keep");
        assert!(!t.path("source/nested").exists());
    }
}

#[test]
fn nested_discovery_and_hidden_filtering() {
    let t = Fixture::new();
    let visible = t.write("one/two/file", b"hello");
    t.write(".hidden/deep/secret", b"secret");
    let mut opts = walk::WalkOpts { recursive: true, only_files: true, hidden: false, ..Default::default() };
    let entries = walk::walk(&[t.0.clone()], &opts);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, visible);
    opts.hidden = true;
    assert_eq!(walk::walk(&[t.0.clone()], &opts).len(), 2);
}

#[cfg(unix)]
#[test]
fn symlink_cycles_terminate_and_moves_reject_links() {
    let t = Fixture::new();
    t.write("source/deep/file", b"keep");
    std::os::unix::fs::symlink(t.path("source"), t.path("source/deep/loop")).unwrap();
    let opts = walk::WalkOpts { recursive: true, follow_links: true, only_files: true, ..Default::default() };
    assert_eq!(walk::walk(&[t.path("source")], &opts).len(), 1);
    assert!(!run(env!("CARGO_BIN_EXE_fmove"), &["-r"], &[&t.path("source"), &t.path("dest")]).status.success());
    assert_eq!(fs::read(t.path("source/deep/file")).unwrap(), b"keep");
}

#[test]
fn parser_paths_and_short_value_option() {
    let p = args::parse(vec!["/home/data".into(), "-e".into(), "needle".into(), "--".into(), "-file".into()], &["e"], &['r']);
    assert_eq!(p.positional, ["/home/data", "-file"]);
    assert_eq!(p.opt("e"), Some("needle"));
    #[cfg(unix)]
    assert_eq!(args::parse(vec!["/r".into()], &[], &['r']).positional, ["/r"]);
}

#[test]
fn scanning_counts_trailing_whitespace_and_crlf() {
    let t = Fixture::new();
    let path = t.write("text", b"hello\r\n ");
    assert_eq!(scan::counts(&path).unwrap(), (2, 1, 8));
    assert!(scan::contains(&path, b"lo\r\n ").unwrap());
    let mut lines = Vec::new();
    scan::for_each_line(&path, |line| lines.push(line.to_vec())).unwrap();
    assert_eq!(lines, [b"hello".to_vec(), b" ".to_vec()]);
}
