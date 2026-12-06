#!/usr/bin/env python3
"""macOS: compare sparse zero files and record per-process RSS using /usr/bin/time."""
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ours = str(Path('target/release/ccb3sum').resolve())
reference = sys.argv[1]
rows = []
with tempfile.TemporaryDirectory(prefix='cc149-large-') as directory:
    path = Path(directory) / 'zeros.bin'
    for size in (1_000_000, 100_000_000, 2_000_000_000):
        with path.open('wb') as f:
            f.truncate(size)
        hashes = []
        for tool in (ours, reference):
            result = subprocess.run(['/usr/bin/time', '-l', tool, '--no-names', str(path)], capture_output=True, text=True, check=True)
            digest = result.stdout.strip()
            hashes.append(digest)
            rss = int(re.search(r'(\d+)\s+maximum resident set size', result.stderr)[1])
            seconds = float(re.search(r'([\d.]+) real', result.stderr)[1])
            rows.append(dict(tool=Path(tool).name, bytes=size, digest=digest, peak_rss_bytes=rss, seconds=seconds))
        assert hashes[0] == hashes[1], size
print(json.dumps(rows, indent=2))
