//! Chrome's shader compiler refuses what the native one accepts: a shift beside another
//! operator needs brackets (`(a >> 5u) & 15u`), or no 3D map starts in the browser.

use std::{fs, path::Path};

const OPERATORS: &str = "&|^+-*/%";

/// Whether the operator at the start of `rest` binds to a shift; `&&` and `||` don't.
fn binds(rest: &[u8]) -> bool {
    match rest {
        [a, b, ..] if a == b && b"&|".contains(a) => false,
        [a, ..] => OPERATORS.as_bytes().contains(a),
        [] => false,
    }
}

/// `text` after its first operand: a name, a number or a call, with its brackets.
fn after_operand(text: &[u8], open: u8, close: u8) -> &[u8] {
    let (mut depth, mut at) = (0, 0);
    while at < text.len() {
        let c = text[at];
        if c == open {
            depth += 1;
        } else if c == close && depth > 0 {
            depth -= 1;
        } else if depth == 0 && !(c.is_ascii_alphanumeric() || c == b'_' || c == b'.') {
            break;
        }
        at += 1;
    }
    &text[at..]
}

fn unbracketed_shift(line: &str) -> bool {
    let code: Vec<u8> = line
        .split("//")
        .next()
        .unwrap()
        .bytes()
        .filter(|c| *c != b' ')
        .collect();
    let reversed: Vec<u8> = code.iter().rev().copied().collect();
    (1..code.len())
        .filter(|&i| matches!(&code[i - 1..=i], b"<<" | b">>"))
        .any(|i| {
            let before = &reversed[code.len() - (i - 1)..];
            binds(after_operand(&code[i + 1..], b'(', b')'))
                || binds(after_operand(before, b')', b'('))
        })
}

#[test]
fn every_shift_beside_another_operator_has_brackets() {
    for bad in ["x|y<<16u;", "f32(one>>5u&15u)", "a >> u32(b) + 1u"] {
        assert!(unbracketed_shift(bad), "{bad}");
    }
    for good in [
        "x|(y<<16u);",
        "f32((one>>5u)&15u)",
        "(h^(h>>vec4u(13)))*3u",
        "a>>1u && b",
    ] {
        assert!(!unbracketed_shift(good), "{good}");
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/board");
    let mut wrong = Vec::new();
    for file in fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()) {
        if file.extension().is_some_and(|e| e == "wgsl") {
            for (n, line) in fs::read_to_string(&file).unwrap().lines().enumerate() {
                if unbracketed_shift(line) {
                    wrong.push(format!("{}:{}: {}", file.display(), n + 1, line.trim()));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "Chrome refuses these shaders:\n{}",
        wrong.join("\n")
    );
}
