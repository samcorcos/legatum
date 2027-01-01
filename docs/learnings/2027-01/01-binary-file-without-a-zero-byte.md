## 2027-01-01: A binary file without a zero byte crashes the peer-review check

- Git calls a file binary only if it finds a zero byte near its start. `cliff.u8` held 16,384 height values and not one zero, so git printed it into the diff as text. `tools/gates/peer_review.py` reads the whole diff as strict UTF-8 and stopped with "can't decode byte 0x86", whatever the reviewers had posted (#5075).
- The file now begins with `RISE` and its width and height as little-endian u32, which have zero bytes. The engine checks that header when it is built (`texels` in `crates/render/src/board/cliff.rs`).
- Give every new raw data file such a header. Before pushing one, `git diff --numstat origin/master...HEAD` must show `-  -` for it.
