# From bytes to a BLAKE3 digest

## Compression

`src/lib.rs` keeps the algorithm together so the whole path is readable. `g` mixes four 32-bit words with wrapping addition, XOR and right rotations of 16, 12, 8 and 7 bits. `compress` applies four column mixes and four diagonal mixes per round, for seven rounds. The message permutation changes which words feed the next round. Input words and output bytes use little-endian order.

State begins with eight chaining-value words, four IV words, the low and high halves of a 64-bit counter, actual block length, and flags. The final XOR yields sixteen output words; ordinary chaining retains eight, whereas root output uses all sixteen.

## Chunks and boundaries

A chunk contains at most 1024 bytes, processed as up to sixteen 64-byte blocks. This implementation buffers one whole chunk, then compresses its blocks when more input arrives or finalization is requested. This simple strategy avoids prematurely treating the last block or last chunk as non-final. Short blocks are zero padded but retain their real length. Empty input is one zero-length block.

CHUNK_START marks the first block, CHUNK_END marks the last. Every block in a chunk uses that chunk's index as its counter. A complete 1024-byte input is one chunk, not one full chunk followed by an empty chunk.

## Tree

Completed chunks enter a stack. Each trailing zero in the completed-chunk count triggers one equal-size subtree merge, like carrying in binary addition. A parent message is the left and right chaining values concatenated, with block length 64, counter zero, and PARENT set. Finalization folds the stack from the right back toward the root.

For 1025 bytes, chunk 0 has 1024 bytes and chunk 1 has one byte. Their parent is the root. For 3072 bytes, all three chunks are full: chunks 0 and 1 form the left parent, then that parent combines with chunk 2. Pairing chunks 1 and 2 first would produce the wrong tree.

```sh
cargo run --release --example make_input -- 3072 | ./target/release/ccb3sum --explain
```

The explanation prints ranges `[start, end)` of chunk indexes. It reconstructs this tree from byte count with bounded work and output. It never prints intermediate chaining values.

## Root and extended output

A chaining value alone loses the information needed to set ROOT later. `Output` therefore retains the inputs to the final compression. `finalize_xof` assembles that descriptor, then `OutputReader` repeatedly compresses it with ROOT and output counters 0, 1, 2, and so on. Each yields 64 bytes. A 131-byte request uses two full output blocks and three bytes of a third. Requesting a longer digest never changes its prefix.

## Modes

Plain hashing starts from the IV. Keyed hashing replaces the IV with eight words from a 32-byte key and applies KEYED_HASH throughout. Key derivation first hashes the context with DERIVE_KEY_CONTEXT, then uses those 32 bytes as the key for material hashing with DERIVE_KEY_MATERIAL. Distinct flags prevent these domains from being interchangeable.

## Debugging with evidence

Start at the shortest failing official vector. Failures around 64 bytes suggest block length or flags; around 1024 suggest chunk finalization; three and five chunks expose tree shape. Only mode-specific failures suggest initial values or domain flags. A correct first 64 output bytes followed by wrong bytes suggests the output counter. Tests also split the same input into differently sized updates, ensuring streaming boundaries never become algorithm boundaries.

Reference: [official specification](https://github.com/BLAKE3-team/BLAKE3-specs/blob/master/blake3.pdf) and [reference implementation](https://github.com/BLAKE3-team/BLAKE3/tree/3d2992d47ca48a023da9f20dd458d1dadc3ab895/reference_impl).
