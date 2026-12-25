//! Gives a number to the rules of the game. A saved game is played again from the beginning of a
//! life, which only ends at the same place with the same rules.

use std::{env, fs, path::Path};

fn add(path: &Path, hash: &mut u32) {
    if path.is_dir() {
        let entries = fs::read_dir(path).expect("the sources can be read");
        let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        paths.iter().for_each(|p| add(p, hash));
    } else {
        for byte in fs::read(path).expect("the sources can be read") {
            *hash = (*hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
    }
}

fn main() {
    let root = env::var("CARGO_MANIFEST_DIR").expect("Cargo gives it");
    let mut hash = 0x811C_9DC5;
    for sources in ["src", "../gng-rom/src"] {
        let path = Path::new(&root).join(sources);
        println!("cargo::rerun-if-changed={}", path.display());
        add(&path, &mut hash);
    }
    println!("cargo::rustc-env=GNG_RULES={hash}");
}
