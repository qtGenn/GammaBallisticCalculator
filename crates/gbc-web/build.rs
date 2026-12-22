use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/snapshots");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("data/snapshots")
        .map(|e| e.unwrap().path())
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy();
            n.starts_with("gamma_") && n.ends_with(".json")
        })
        .collect();
    files.sort();
    let latest = files.last().expect("no snapshot in data/snapshots");
    println!("cargo:rerun-if-changed={}", latest.display());
    println!(
        "cargo:rustc-env=GBC_SNAPSHOT={}",
        latest.canonicalize().unwrap().display()
    );
}
