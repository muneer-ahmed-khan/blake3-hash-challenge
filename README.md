# ccb3sum — Coding Challenge #149

A from-scratch, scalar BLAKE3 implementation in Rust. Hash files or streams, request extended output, authenticate with a key, or derive keys from a context. The runtime has no dependencies. The official BLAKE3 crate is used only for tests.

## Build and use

Install a stable Rust toolchain, then from this directory:

```sh
cargo build --locked --release
printf 'hello world' | ./target/release/ccb3sum
cargo run --release --example make_input -- 1025 > /tmp/input_1025.bin
./target/release/ccb3sum --explain /tmp/input_1025.bin
./target/release/ccb3sum -l 131 --no-names /tmp/input_1025.bin
printf 'whats the Elvish word for friend' | ./target/release/ccb3sum --keyed /tmp/input_1025.bin
./target/release/ccb3sum --derive-key 'BLAKE3 2019-12-27 16:29:52 test vectors context' /tmp/input_1025.bin
```

Optional installation: `cargo install --path . --locked`. Run `ccb3sum --help` for all flags. Use `--` before filenames starting with a dash. No filename, or `-`, reads stdin. Multiple `-` arguments consume the same stream sequentially. `--keyed` reserves stdin for exactly 32 raw key bytes and requires file inputs. Keyed and derive-key modes cannot be combined.

Output is lowercase hex, two spaces, and the filename. `--no-names` prints only hex. Backslashes, carriage returns and newlines in filenames are escaped; an escaped line starts with a backslash, matching upstream on Unix. Invalid Unicode paths are displayed lossily where the filesystem permits them. Exit status: 0 success, 1 I/O or key-length error, 2 invalid arguments. A failed input does not prevent later files from being hashed.

`--length` counts bytes, not hex characters, and accepts zero. Input and output are each limited to u64::MAX bytes. Output is streamed. `--explain` writes a structural tree summary to stderr, capped at 24 merge events, without exposing bytes, keys, contexts or intermediate values. Explanation reconstructs the mathematical tree from the actual input count; it is not a compression trace.

## Library

```rust
use ccb3sum::Hasher;
let mut hasher = Hasher::new();
hasher.update(b"hello ")?;
hasher.update(b"world")?;
let digest = hasher.finalize();
let mut extended = [0; 131];
hasher.finalize_xof().fill(&mut extended)?;
assert_eq!(digest, extended[..32]);
# Ok::<(), std::io::Error>(())
```

Finalization borrows the state: repeat it or continue adding input. `Hasher::new_keyed` accepts a 32-byte array; `Hasher::new_derive_key` accepts a UTF-8 context. OutputReader also implements `std::io::Read`. State holds one 1024-byte chunk and a small chaining-value stack; CLI reads use a 64 KiB buffer.

## Verify and learn

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
```

After the first dependency download, add `--offline` to Cargo commands. See [walkthrough](docs/WALKTHROUGH.md), [verification results](docs/VERIFICATION.md), [plan](PLAN.md), and [fixture provenance](tests/fixtures/UPSTREAM.md). CI configuration is ready for a repository rooted at this project folder; hosted CI has not been run.

This is an educational implementation, not an audited cryptographic library. SIMD, parallel hashing, mmap, raw output and checksum-file verification are outside this version's scope.
