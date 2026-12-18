# SwiftCore

A Windows-focused Rust toolbox for file search, content search, transfers,
hashing, and system inspection. Eighteen small executables share buffered I/O
and parallel file-processing primitives.

SwiftCore runs alongside Windows tools. It does not replace kernel components,
modify system services, or install itself over Windows executables.

## Build

Install stable Rust with the MSVC toolchain and Visual Studio C++ Build Tools.
From a Developer PowerShell:

```powershell
cargo test --locked
cargo build --locked --release
.\target\release\fsys.exe
.\target\release\fdir.exe -l .
```

Executables are in `target/release`. Copy the desired tools to a directory on
your user PATH. Remove those files to uninstall.

Linux builds support development and regression testing; Windows system
inspection uses Win32 APIs.

## Tools

| Executable | Purpose | Example |
| --- | --- | --- |
| `fdir` | Directory listing with sizes and timestamps | `fdir -rl .` |
| `fls` | Compact directory listing | `fls -s .` |
| `ffind` | Recursive filename substring search | `ffind -i report .` |
| `fgrep` | Literal text search, parallel across files | `fgrep -rn error .` |
| `ftype` | Stream files to stdout | `ftype -n notes.txt` |
| `fcopy` | Copy files and directory trees | `fcopy source.txt copy.txt` |
| `fmove` | Move files and directory trees | `fmove source.txt moved.txt` |
| `fdel` | Delete explicitly named paths | `fdel disposable.txt` |
| `ftree` | Directory tree display | `ftree .` |
| `fdu` | Logical file bytes grouped by directory | `fdu --top 20 .` |
| `fwhere` | Search PATH for a command | `fwhere -a cargo` |
| `fps` | Process snapshot | `fps --name explorer` |
| `fkill` | Terminate a selected process | `fkill 12345` |
| `fhash` | SHA-256, CRC32, or FNV-1a hashes | `fhash --algo sha256 archive.zip` |
| `fsys` | CPU and memory snapshot | `fsys` |
| `fenv` | Sorted environment variables | `fenv --prefix USER` |
| `fstat` | File metadata | `fstat notes.txt` |
| `flines` | Line, word, and byte counts | `flines notes.txt` |

Use `-h` for command syntax. Quote paths containing spaces. These tools have
their own CLI contracts, not complete compatibility with CMD or PowerShell.
`fgrep` searches literals, not regular expressions. Case-insensitive content
search uses ASCII case folding. Timestamps are displayed in UTC.

`fdu` reports logical file lengths, not allocated clusters or deduplicated
storage. Process memory availability depends on the platform. File deletion
does not use the Recycle Bin. On Windows, process termination is immediate.

## Performance

- Large reusable buffers for streaming file I/O.
- Rayon work-stealing for independent file operations.
- `memchr` literal matching.
- Release builds use optimization level 3, fat LTO, and one codegen unit.

These are implementation choices, not a guarantee of beating native tools.
Storage latency, cache state, file sizes, thread count, and output rendering
can dominate runtime. Use `RAYON_NUM_THREADS` to bound worker count.

Run the reproducible local workload:

```powershell
python scripts/benchmark.py --bin-dir target/release --files 2000 --bytes 8192 --runs 5
```

The script generates its own temporary corpus, checks expected matches and
hashes before timing, suppresses output rendering, and prints JSON containing
the machine description and elapsed-time samples. It measures SwiftCore alone;
it does not establish a comparison with Windows built-ins. Repeated runs are
typically warm-cache measurements.

## Validation

GitHub Actions runs tests and release builds on Windows and Linux. Windows
release executables are uploaded as a workflow artifact. Cross-compiling on
Linux checks compilation but does not establish Windows runtime correctness.

## License

MIT. See [LICENSE](LICENSE).
