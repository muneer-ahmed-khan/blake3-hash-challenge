# Verification — 2026-12-06

Environment: macOS 27.0.1, Darwin arm64; rustc 1.99.1, Cargo 1.99.1. Reference library and isolated official b3sum installation: 1.8.9. Fixture revision is recorded in tests/fixtures/UPSTREAM.md.

## Passed

- 11 automated tests: two internal tests, six CLI tests, three core integration tests.
- All 35 official cases × three modes × six input partition sizes at 131 output bytes (630 full-vector comparisons), with 32-byte prefixes and split output reads also checked.
- 80 deterministic randomized input lengths, plain/keyed/derive-key modes, alternate keys, empty/Unicode contexts, and output lengths 0, 1, 16, 32, 63, 64, 65, 131, 1025 compared with the official library.
- Finalize then continue; empty updates; input/output overflow rejection; root output counters above 32 bits compared with upstream.
- CLI stdin, multiple files, missing paths, directories, unreadable files, bad arguments, invalid keys, conflicting modes, filename escaping, bounded explanation, and broken stdout pipe.
- Direct official b3sum CLI comparisons for spaces, backslashes, newlines and carriage returns in paths; plain, XOF, keyed and derive-key output for generated 1025-byte input.
- Input generator output checked byte-for-byte against the repeating 0–250 pattern.
- `cargo fmt --check`, `cargo clippy --locked --offline --all-targets -- -D warnings`, `cargo test --locked --offline --all-targets`, and release build.
- A clean temporary source copy built offline in release mode and produced the README hello-world digest. Runtime dependency-free build confirmed; no project target artifacts were copied.

The first filename test failed because this macOS filesystem rejects invalid UTF-8 names (OS error 92). That creation case is now conditional on filesystem support; Linux CI retains coverage. A later lint check caught a decimal permission literal in a test; changed to explicit octal and lint passed.

## Large input and memory

`scripts/verify_large.py /path/to/b3sum` creates temporary sparse files whose contents read as zeros, runs both binaries with macOS `/usr/bin/time -l`, checks equality, and removes the files. Sparse allocation reduces disk consumption without changing the bytes hashed. Raw results: [large-results.json](large-results.json).

| Input bytes | ccb3sum wall time | ccb3sum peak RSS | Digest match |
| ---: | ---: | ---: | --- |
| 1,000,000 | 0.79 s | 1,933,312 bytes | Yes |
| 100,000,000 | 0.30 s | 1,933,312 bytes | Yes |
| 2,000,000,000 | 6.33 s | 1,933,312 bytes | Yes |

The 2 GB digest is `e7fc421dc1e8edf648ce9f3c2e467beb6e8bfef47723c09e1121e47517a999ad`. Observed throughput for that run was approximately 316 MB/s. These are single-run wall times, affected by startup and filesystem caches, not controlled benchmarks. The smaller first run includes cold-start effects. Official b3sum used its default mmap/parallel behavior, so its RSS is not an equivalent streaming-memory comparison.

## Limits

Linux/hosted CI has been configured but not executed here. Invalid UTF-8 filenames cannot be created on this tested macOS filesystem. No SIMD or multicore optimization is claimed. The custom implementation is educational and has not undergone a cryptographic security audit. No public repository or release was created.
