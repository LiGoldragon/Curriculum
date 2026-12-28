//! Curriculum's own file formats and its Matrix are generated from
//! curriculum.logos and matrix.logos by logos-zero, with the projection
//! formats; the committed Rust must equal fresh generation.

use logos_zero::{Actualizing, File, Generating, Potential};

fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest"));
    for (source_path, generated_path) in [
        ("curriculum.logos", "src/generated.rs"),
        ("matrix.logos", "src/matrix.rs"),
        ("projection.logos", "src/projection_types.rs"),
    ] {
        println!("cargo:rerun-if-changed={source_path}");
        println!("cargo:rerun-if-changed={generated_path}");
        let source = std::fs::read_to_string(root.join(source_path)).expect("source");
        let file = Potential::<File>::from(source)
            .actualize()
            .unwrap_or_else(|_| panic!("read {source_path}"));
        let generated = file
            .generate()
            .unwrap_or_else(|_| panic!("generate {source_path}"));
        assert_eq!(
            generated.rust,
            std::fs::read_to_string(root.join(generated_path)).expect("generated"),
            "{generated_path} is stale; regenerate it from {source_path}"
        );
    }
}
