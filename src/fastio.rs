//! Large-buffer I/O primitives shared by every tool.

use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;

/// One megabyte. Large enough that syscalls stop being the bottleneck.
pub const BUF: usize = 1024 * 1024;

pub fn out() -> BufWriter<io::Stdout> {
    BufWriter::with_capacity(BUF, io::stdout())
}

pub fn err() -> BufWriter<io::Stderr> {
    BufWriter::with_capacity(BUF, io::stderr())
}

/// Copy one file with a single large buffer. Returns bytes written.
///
/// The destination is never truncated before the copy succeeds: with
/// `overwrite`, data goes to a temporary sibling that is renamed over the
/// destination only after a full write. Copying a file onto itself or onto
/// one of its hard links is rejected.
pub fn copy_file(src: &Path, dst: &Path, overwrite: bool) -> io::Result<u64> {
    let src_md = std::fs::metadata(src)?;
    if src_md.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{}: is a directory", src.display()),
        ));
    }
    if let Ok(dst_md) = std::fs::metadata(dst) {
        if dst_md.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{}: is a directory", dst.display()),
            ));
        }
        if !overwrite {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{}: destination exists", dst.display()),
            ));
        }
    }

    let reader = File::open(src)?;
    if let Ok(probe) = File::open(dst) {
        if same_file(&reader, &probe) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{} and {} are the same file", src.display(), dst.display()),
            ));
        }
    }
    let mut reader = reader;
    let mut buf = vec![0u8; BUF];

    if overwrite {
        let mut tmp = dst.as_os_str().to_owned();
        tmp.push(format!(".swiftcore-tmp-{}", std::process::id()));
        let tmp = std::path::PathBuf::from(tmp);
        let result = (|| -> io::Result<u64> {
            let mut writer = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp)?;
            let mut total = 0u64;
            loop {
                let n = reader.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                writer.write_all(&buf[..n])?;
                total += n as u64;
            }
            writer.flush()?;
            drop(writer);
            std::fs::rename(&tmp, dst)?;
            Ok(total)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        return result;
    }

    let mut writer = OpenOptions::new().write(true).create_new(true).open(dst)?;
    let mut total = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n])?;
        total += n as u64;
    }
    writer.flush()?;
    Ok(total)
}

#[cfg(unix)]
fn same_file(a: &File, b: &File) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (a.metadata(), b.metadata()) {
        (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
        _ => false,
    }
}

#[cfg(windows)]
fn same_file(a: &File, b: &File) -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };
    unsafe {
        let mut ia: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        let mut ib: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        if GetFileInformationByHandle(a.as_raw_handle() as _, &mut ia) == 0 {
            return false;
        }
        if GetFileInformationByHandle(b.as_raw_handle() as _, &mut ib) == 0 {
            return false;
        }
        ia.dwVolumeSerialNumber == ib.dwVolumeSerialNumber
            && ia.nFileIndexHigh == ib.nFileIndexHigh
            && ia.nFileIndexLow == ib.nFileIndexLow
    }
}

#[cfg(not(any(unix, windows)))]
fn same_file(a: &File, b: &File) -> bool {
    match (a.metadata(), b.metadata()) {
        (Ok(x), Ok(y)) => x.len() == y.len() && x.modified().ok() == y.modified().ok(),
        _ => false,
    }
}

/// Stream a whole file into a writer with one large buffer.
pub fn dump_file<W: Write>(src: &Path, writer: &mut W) -> io::Result<u64> {
    let mut reader = File::open(src)?;
    let mut buf = vec![0u8; BUF];
    let mut total = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n])?;
        total += n as u64;
    }
    Ok(total)
}
