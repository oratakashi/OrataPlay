use std::fs;
use std::path::Path;

#[path = "../crates/orata-dex/tests/samples/mod.rs"]
mod samples;

fn main() -> std::io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let corpus = root.join("corpus/dex_parse");
    write_link_corpus(root)?;
    write_apk_corpus(root)?;
    fs::create_dir_all(&corpus)?;
    for (index, data) in samples::all().into_iter().enumerate() {
        fs::write(corpus.join(format!("sample-{index}.dex")), data)?;
    }
    for kind in ["art/valid", "art/invalid", "d8"] {
        let fixtures = root.join("../crates/orata-dex/tests/fixtures").join(kind);
        for entry in fs::read_dir(fixtures)? {
            let path = entry?.path();
            if path.extension().is_some_and(|extension| extension == "dex") {
                let name = path.file_name().expect("nama file");
                fs::copy(&path, corpus.join(name))?;
            }
        }
    }
    Ok(())
}

/// Arsipnya, dan binary XML di dalamnya supaya parser XML tidak terhalang ZIP.
fn write_apk_corpus(root: &Path) -> std::io::Result<()> {
    let corpus = root.join("corpus/apk_parse");
    fs::create_dir_all(&corpus)?;
    let apk = fs::read(root.join("../crates/orata-apk/tests/fixtures/contoh.apk"))?;
    let mut archive = orata_apk::zip::Archive::new(std::io::Cursor::new(&apk)).expect("contoh.apk");
    let names: Vec<String> = archive.names().map(str::to_owned).collect();
    for (index, name) in names.iter().enumerate() {
        let content = archive.read(name, 1 << 20).expect("entri contoh.apk");
        fs::write(corpus.join(format!("entri-{index}")), content)?;
    }
    drop(archive);
    fs::write(corpus.join("contoh.apk"), apk)
}

/// Linker butuh hierarki kelas yang nyata, yang tidak ada di contoh parser.
fn write_link_corpus(root: &Path) -> std::io::Result<()> {
    let corpus = root.join("corpus/dex_link");
    fs::create_dir_all(&corpus)?;
    for (name, source) in [
        (
            "dispatch.dex",
            "../crates/orata-vm/tests/fixtures/dispatch/dispatch.dex",
        ),
        ("bootstrap.dex", "../java/bootstrap/bootstrap.dex"),
    ] {
        fs::copy(root.join(source), corpus.join(name))?;
    }
    Ok(())
}
