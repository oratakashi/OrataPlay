//! Menegakkan aturan PRD bagian 2 yang tidak bisa dinyatakan lewat lint workspace.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Crate yang menurut PRD wajib memakai `#![forbid(unsafe_code)]`.
const UNSAFE_FORBIDDEN: [&str; 3] = ["orata-dex", "orata-apk", "orata-ipc"];

fn crate_dirs() -> Vec<PathBuf> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crate berada di folder crates");
    let dirs: Vec<_> = fs::read_dir(crates)
        .expect("folder crates terbaca")
        .map(|entry| entry.expect("entri terbaca").path())
        .filter(|path| path.join("Cargo.toml").is_file())
        .collect();
    assert!(!dirs.is_empty());
    dirs
}

fn read(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .replace("\r\n", "\n")
}

#[test]
fn every_crate_inherits_workspace_lints() {
    for dir in crate_dirs() {
        let manifest = read(&dir.join("Cargo.toml"));
        assert!(
            manifest.contains("[lints]\nworkspace = true"),
            "{} tidak mewarisi lint workspace",
            dir.display()
        );
    }
}

#[test]
fn untrusted_input_crates_forbid_unsafe() {
    for dir in crate_dirs() {
        let name = dir.file_name().unwrap_or_default().to_string_lossy();
        if UNSAFE_FORBIDDEN.contains(&name.as_ref()) {
            let source = read(&dir.join("src/lib.rs"));
            assert!(
                source.lines().any(|line| line == "#![forbid(unsafe_code)]"),
                "{name} wajib memakai #![forbid(unsafe_code)]"
            );
        }
    }
}

/// Semua catatan di `docs/`, dengan nama file tanpa ekstensi sebagai kunci.
fn notes() -> BTreeMap<String, String> {
    fn collect(dir: &Path, notes: &mut BTreeMap<String, String>) {
        for entry in fs::read_dir(dir).expect("folder docs terbaca") {
            let path = entry.expect("entri terbaca").path();
            if path.is_dir() {
                collect(&path, notes);
            } else if path.extension().is_some_and(|extension| extension == "md") {
                let name = path.file_stem().unwrap_or_default().to_string_lossy();
                let previous = notes.insert(name.to_string(), read(&path));
                // Obsidian mencari catatan berdasarkan nama, jadi nama harus unik.
                assert!(previous.is_none(), "ada dua catatan bernama {name}");
            }
        }
    }
    let mut notes = BTreeMap::new();
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    collect(&docs, &mut notes);
    notes
}

/// Tujuan semua `[[wikilink]]` sebagai (catatan, judul), di luar blok dan potongan kode.
fn links(text: &str) -> Vec<(String, String)> {
    let mut links = Vec::new();
    for block in text.split("```").step_by(2) {
        for prose in block.lines().flat_map(|line| line.split('`').step_by(2)) {
            for link in prose.split("[[").skip(1) {
                let (link, _) = link.split_once("]]").expect("wikilink ditutup");
                let target = link.split('|').next().unwrap_or_default();
                let target = target.trim_end_matches('\\');
                let (note, heading) = target.split_once('#').unwrap_or((target, ""));
                links.push((note.to_owned(), heading.to_owned()));
            }
        }
    }
    links
}

/// Obsidian mengabaikan tanda baca saat mencocokkan judul.
fn heading_key(heading: &str) -> String {
    heading
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[test]
fn handbook_links_resolve() {
    let notes = notes();
    for (name, text) in &notes {
        for (note, heading) in links(text) {
            let target = if note.is_empty() { name } else { &note };
            let target_text = notes
                .get(target)
                .unwrap_or_else(|| panic!("{name}: tautan putus ke [[{target}]]"));
            let found = target_text
                .lines()
                .filter(|line| line.starts_with('#'))
                .any(|line| heading_key(line) == heading_key(&heading));
            assert!(
                heading.is_empty() || found,
                "{name}: judul tidak ada, [[{target}#{heading}]]"
            );
        }
    }
}

#[test]
fn every_note_is_reachable_from_home() {
    let notes = notes();
    let mut reached = BTreeSet::new();
    let mut pending = vec!["Home".to_owned()];
    while let Some(name) = pending.pop() {
        if let Some(text) = notes.get(&name)
            && reached.insert(name)
        {
            pending.extend(links(text).into_iter().map(|(note, _)| note));
        }
    }
    for (name, text) in &notes {
        assert!(
            reached.contains(name),
            "{name} tidak bisa dicapai dari Home"
        );
        assert!(text.starts_with("---\ntags: ["), "{name} tidak punya tags");
    }
}
