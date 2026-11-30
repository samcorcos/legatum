//! Optional output-only diagnostics. Never supplies data to a brain or the resolver.
use serde_json::Value;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::PathBuf;

pub struct Config {
    directory: PathBuf,
    first: u32,
    last: u32,
}

impl Config {
    pub fn new(directory: String, window: &str) -> Self {
        let (first, last) = window.split_once(':').expect("trace window START:END");
        let (first, last) = (
            first.parse().expect("trace start turn"),
            last.parse().expect("trace end turn"),
        );
        assert!(first > 0 && first <= last, "invalid trace window");
        Self {
            directory: directory.into(),
            first,
            last,
        }
    }

    pub fn contains(&self, turn: u32) -> bool {
        self.first <= turn && turn <= self.last
    }

    pub fn open(&self, arm: usize, seed: u64) -> BufWriter<File> {
        std::fs::create_dir_all(&self.directory).expect("create trace directory");
        // Numeric names avoid using arbitrary arm labels as paths. Refuse overwrites.
        let path = self.directory.join(format!("arm-{arm}-seed-{seed}.jsonl"));
        BufWriter::new(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .expect("create new trace file (use a fresh directory)"),
        )
    }
}

pub fn write(out: &mut impl Write, record: &Value) {
    serde_json::to_writer(&mut *out, record).expect("serialize decision trace");
    writeln!(out).expect("write decision trace");
    out.flush().expect("flush decision trace");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_includes_only_its_boundaries_and_interior() {
        let c = Config::new("unused".into(), "122:132");
        assert!(!c.contains(121));
        assert!(c.contains(122));
        assert!(c.contains(127));
        assert!(c.contains(132));
        assert!(!c.contains(133));
    }

    #[test]
    #[should_panic(expected = "invalid trace window")]
    fn reversed_window_is_rejected() {
        Config::new("unused".into(), "132:122");
    }

    #[test]
    fn records_remain_separate_json_lines() {
        let mut out = Vec::new();
        let a = serde_json::json!({"planning_view": {"turn": 122}, "post_hoc_events": []});
        write(&mut out, &a);
        write(&mut out, &a);
        let text = String::from_utf8(out).unwrap();
        let records: Vec<Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(records, vec![a.clone(), a]);
    }
}
