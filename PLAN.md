# Challenge #149 — BLAKE3 implementation plan

Status: Implemented and verified locally on 2026-12-06. See docs/VERIFICATION.md.

## Decisions

Build a complete implementation with a learning walkthrough, covering steps zero through nine. Use Rust: explicit wrapping u32 arithmetic, byte conversions, streaming I/O, and a native executable fit this task. Rust and Cargo are available locally. Target macOS first, with portable code and Linux CI configuration. Keep the hashing core dependency-free; use development dependencies for JSON test vectors and independent comparisons as needed.

Implement the algorithm ourselves. The official implementation is a test oracle, never the runtime hashing engine. Work in `coding-challenges/149-blake3`. Deliver a `ccb3sum` executable plus reusable library. No web app, account system, or remote service is needed. No publication or commits are part of this planning task.

## User experience and scope

The user should finish with confidence both that hashes match and that they understand why. Default CLI output remains predictable for shell pipelines. Errors identify the affected file and allow subsequent files to continue.

Required interface:

- `ccb3sum [OPTIONS] [FILE ...]`: stdin when omitted; `-` also means stdin.
- Default output: lowercase 32-byte digest, two spaces, filename (or `-`).
- `-l, --length BYTES`: nonnegative output byte count, default 32; validate malformed, negative and overflowing values. Stream extended output instead of allocating its entire requested length.
- `--no-names`: output digest only.
- `--keyed`: read exactly 32 raw bytes from stdin, reject shorter or longer keys; require files and reject `-`. Do not strip newlines.
- `--derive-key CONTEXT`: use UTF-8 context bytes and file or stdin material. Mutually exclusive with `--keyed`.
- `--help` and `--version`; exit 0 on success, 1 for I/O failures, 2 for invalid usage. Handle stdout write failures without panics.
- Escape unusual filenames according to verified b3sum behavior; test spaces, backslashes, newlines and non-UTF-8 paths where supported.

One deliberate extension: `--explain`, emitting bounded structural information to stderr while stdout stays compatible. Show byte/block/chunk counts, tree merges, and root/output-block roles. Never print input bytes, keys, context material or intermediate chaining values. Keep large-input output bounded by summarizing after a fixed event limit. Explain empty input explicitly.

## Architecture

- `compress`: IV, flags, G mixing, seven rounds, message permutation, little-endian words, wrapping operations and full compression output.
- `chunk`: keep the final block pending so exact block/chunk boundaries receive correct end flags; retain actual unpadded block length.
- `hasher`: incremental update, current chunk and a chaining-value stack; merge completed chunks according to binary chunk counts. Retain the final output descriptor for root finalization.
- `output`: root output reader with independent output-block counter and partial-block handling. Repeated finalization must be deterministic and must not consume the hasher.
- `modes`: plain IV, keyed initial words, and separate context/material key-derivation domains.
- `cli`: argument validation, file iteration, bounded read buffer, formatting, stderr diagnostics and exit status aggregation.
- `examples/make_input`: stream the repeating byte pattern 0 through 250 for a requested length.

Working memory consists of a fixed read buffer, one chunk state, and O(log chunks) chaining values; neither files nor extended output are held in full. Validate counter limits rather than silently wrapping input/output positions.

## Ordered implementation and verification

1. Read the official paper/reference, pin the source revision, vendor official test vectors with source/license notes, and establish Cargo project/tests. Record toolchain and reference versions.
2. Implement compression and single-block hashing. Pass empty, a, hello world, 63 and 64-byte cases.
3. Implement chunk state. Pass 65, 127, 128, 129, 1023 and 1024-byte cases; verify zero-length updates.
4. Implement the streaming tree. Test 1025, 2048, 2049, 3072, 3073, 5120 and 102400 bytes, including unbalanced trees and chunk counters above 32 bits in targeted compression tests.
5. Implement output reader. Test 0, 1, 16, 32, 63, 64, 65 and 131-byte outputs, prefix consistency and split output reads.
6. Complete CLI file/stdin handling and errors. Verify missing/unreadable inputs, directories, mixed good/bad files, argument conflicts and exact output formatting using subprocess tests.
7. Add keyed hashing and derive-key mode. Test key lengths 0, 31, 32 and 33, alternate keys/contexts, Unicode and empty contexts, and prohibited stdin combinations.
8. Run every official vector in all three modes for the complete 131-byte output. Test varied update partitions and deterministic randomized differential cases against the official implementation. Tests must remain runnable offline once dependencies are fetched.
9. Add bounded explanation output, walkthrough and reproducible examples. Check that explain mode leaves digests unchanged and does not expose input/key material.
10. Run format, lint and full tests. Compare a 2,000,000,000-byte zero input with official b3sum and measure peak RSS at increasing sizes; use temporary disk space or a generated stream, document the method, and clean up. Report actual throughput without promising SIMD-level speed.

## Acceptance criteria

All official vectors pass in all three modes; all required CLI behavior and errors have automated coverage; incremental partitioning does not change results; the large-input digest matches the independent oracle; measured memory does not scale with file size. Formatting and lint checks pass. README commands work from a clean checkout. Any unrun platform or resource test is explicitly recorded as pending rather than counted as passed.

Deliver source, Cargo metadata/lockfile, tests and fixtures, input generator, README quickstart, algorithm walkthrough, verification report, and CI configuration. Keep documentation concise and clearly distinguish this educational implementation from the audited upstream library.

## Experience ambition (11-star exercise)

Current state: a challenge brief, with no implementation to rate yet.

- 1-star: incorrect hashes with no useful clue.
- 3-star: happy-path hashing works, boundaries remain uncertain.
- 5-star: all challenge requirements pass reproducible tests.
- 7-star: one-command setup and diagnostics make use effortless.
- 9-star: a failing boundary becomes understandable through a small tree explanation and matching test.
- 11-star aspiration: the owner can confidently teach the entire algorithm using their own tool and evidence.

Most achievable move: pair a 1025-byte and 3072-byte explanation with the corresponding tests and walkthrough. This connects the difficult tree rules to visible evidence. Cost: a small bounded observer and documentation after correctness is established. The same fixtures serve tests, examples and explanations, making the learning experience repeatable without duplicating the algorithm. No subjective star rating is claimed as achieved.

## Practical scope and alternatives

Correctness and clarity are controllable; available upstream tools and machine resources must be verified. If b3sum is unavailable, install it in an isolated tool directory or use the official crate as a development-only oracle. If disk space is tight, stream generated zeros to both tools. Start with the empty-input test, then expand through boundaries before adding modes.

Defer checksum verification, raw output, parallel hashing, SIMD and mmap until the complete challenge passes. These are future possibilities, not delivery requirements. Publication is a later owner decision. There are no remaining product questions blocking this plan; implementation was authorized and completed after owner review.

## Sources

- Official implementation, reference and specification links: https://github.com/BLAKE3-team/BLAKE3
- Official vectors: https://github.com/BLAKE3-team/BLAKE3/blob/master/test_vectors/test_vectors.json
- Challenge requirements: owner-provided Coding Challenge #149 newsletter.
