use std::fs;
use std::path::Path;

#[path = "../crates/orata-dex/tests/samples/mod.rs"]
mod samples;

fn main() -> std::io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let corpus = root.join("corpus/dex_parse");
    fs::create_dir_all(&corpus)?;
    for (index, data) in samples::all().into_iter().enumerate() {
        fs::write(corpus.join(format!("sample-{index}.dex")), data)?;
    }
    for kind in ["valid", "invalid"] {
        let fixtures = root
            .join("../crates/orata-dex/tests/fixtures/art")
            .join(kind);
        for entry in fs::read_dir(fixtures)? {
            let path = entry?.path();
            let name = path.file_name().expect("nama file");
            fs::copy(&path, corpus.join(name))?;
        }
    }
    Ok(())
}
