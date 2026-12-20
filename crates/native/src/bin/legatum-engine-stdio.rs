//! The native engine over standard input and output, one JSON request per line in and one answer per line out.
//! The browser tests use it to stand in for the iPhone app's bridge (`app/e2e-hosted/native-engine.spec.ts`).
use std::io::{BufRead, Write};

fn main() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if writeln!(out, "{}", legatum_native::call(&line))
            .and_then(|()| out.flush())
            .is_err()
        {
            break;
        }
    }
}
