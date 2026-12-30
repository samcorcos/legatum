use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=rules-changes");
    let mut version: u32 = fs::read_to_string("rules-changes/BASE")
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    for file in fs::read_dir("rules-changes").unwrap() {
        let file = file.unwrap();
        let name = file.file_name().into_string().unwrap();
        assert!(
            file.file_type().unwrap().is_file(),
            "not a regular file: {name}"
        );
        if name == "BASE" {
            continue;
        }
        let slug = name
            .strip_suffix(".md")
            .expect("expected a rules history .md file");
        assert!(
            slug.split('-').all(|part| !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())),
            "invalid rules entry: {name}"
        );
        version = version.checked_add(1).unwrap();
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("rules_version.rs"), version.to_string()).unwrap();
}
