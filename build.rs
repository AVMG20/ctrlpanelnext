use std::fmt::Write;
use std::path::Path;
use std::{env, fs};

fn main() {
    println!("cargo::rerun-if-changed=database/migrations");
    println!("cargo::rerun-if-changed=database/schema");
    println!("cargo::rerun-if-changed=templates");

    bundle_templates();
}

/// Embeds every `templates/*.json` so the seeder works from a release binary without the source tree.
fn bundle_templates() {
    let directory = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("templates");
    let mut files: Vec<_> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
        .collect();
    files.sort();

    let mut source = String::from("&[\n");
    for path in files {
        let name = path.file_name().unwrap().to_str().unwrap();
        writeln!(source, "    ({name:?}, include_str!({:?})),", path.display()).unwrap();
    }
    source.push(']');

    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("templates.rs"), source).unwrap();
}
