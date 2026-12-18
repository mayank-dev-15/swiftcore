"""Generate a temporary corpus, verify results, then time SwiftCore."""

import argparse
import hashlib
import json
import os
import platform
from pathlib import Path
import statistics
import subprocess
import tempfile
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin-dir", type=Path, required=True)
    parser.add_argument("--files", type=int, default=2000)
    parser.add_argument("--bytes", type=int, default=8192)
    parser.add_argument("--runs", type=int, default=5)
    args = parser.parse_args()
    if args.files < 1 or args.bytes < 32 or args.runs < 1:
        parser.error("files/runs must be positive and bytes must be at least 32")
    suffix = ".exe" if os.name == "nt" else ""
    bins = args.bin_dir.resolve()
    payload = (b"swiftcore-benchmark-marker\n" + b"x" * args.bytes)[:args.bytes]
    report = {
        "platform": platform.platform(),
        "cpu_count": os.cpu_count(),
        "files": args.files,
        "bytes_per_file": args.bytes,
        "rayon_threads": os.environ.get("RAYON_NUM_THREADS", "default"),
        "results": {},
    }
    with tempfile.TemporaryDirectory(prefix="swiftcore-bench-") as tmp:
        root = Path(tmp)
        for i in range(args.files):
            folder = root / f"group-{i % 16:02}"
            folder.mkdir(exist_ok=True)
            (folder / f"item-{i:06}.txt").write_bytes(payload)
        sample = next(root.rglob("*.txt"))
        commands = {
            "filename_search": [str(bins / ("ffind" + suffix)), "item-", str(root)],
            "literal_search": [str(bins / ("fgrep" + suffix)), "-rl",
                               "swiftcore-benchmark-marker", str(root)],
            "sha256": [str(bins / ("fhash" + suffix)), str(sample)],
        }
        for name, command in commands.items():
            checked = subprocess.run(command, check=True, capture_output=True, text=True)
            if name == "sha256":
                if checked.stdout.split()[0] != hashlib.sha256(payload).hexdigest():
                    raise RuntimeError("SHA-256 validation failed")
            elif len(checked.stdout.splitlines()) != args.files:
                raise RuntimeError(f"{name}: incomplete result set")
            samples = []
            for _ in range(args.runs):
                start = time.perf_counter()
                subprocess.run(command, check=True, stdout=subprocess.DEVNULL)
                samples.append(time.perf_counter() - start)
            report["results"][name] = {
                "seconds": samples,
                "median_seconds": statistics.median(samples),
            }
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
