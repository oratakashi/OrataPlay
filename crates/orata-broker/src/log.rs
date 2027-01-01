//! Log terstruktur, satu objek JSON per baris, dirotasi menurut ukuran.

use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// File lama yang disimpan, di luar yang sedang ditulis.
const KEPT: u32 = 3;

/// Hanya instance utama yang menulis, dari satu thread.
pub(crate) struct Log {
    folder: PathBuf,
    max: u64,
}

impl Log {
    pub(crate) fn new(folder: PathBuf, max: u64) -> Self {
        Self { folder, max }
    }

    /// Log yang gagal ditulis diabaikan, supaya broker tetap jalan.
    pub(crate) fn write(&self, event: &str, fields: &[(&str, &str)]) {
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_millis());
        let mut line = format!("{{\"ms\":{millis},\"event\":{}", quote(event));
        for (name, value) in fields {
            let _ = write!(line, ",{}:{}", quote(name), quote(value));
        }
        line.push_str("}\n");

        let current = self.folder.join("broker.log");
        if fs::metadata(&current).is_ok_and(|file| file.len() >= self.max) {
            for number in (1..KEPT).rev() {
                let _ = fs::rename(self.old(number), self.old(number + 1));
            }
            let _ = fs::rename(&current, self.old(1));
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&current) {
            let _ = file.write_all(line.as_bytes());
        }
    }

    fn old(&self, number: u32) -> PathBuf {
        self.folder.join(format!("broker.{number}.log"))
    }
}

/// String JSON. Nilai dari luar tidak bisa membuat baris atau field palsu.
fn quote(text: &str) -> String {
    let mut quoted = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                quoted.push('\\');
                quoted.push(c);
            }
            c if c.is_control() => {
                let _ = write!(quoted, "\\u{:04x}", u32::from(c));
            }
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_and_rotates() {
        let folder = std::env::temp_dir().join(format!("orata-log-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let log = Log::new(folder.clone(), 1);
        for number in 0..10 {
            log.write("nomor", &[("n", &number.to_string())]);
        }
        log.write("jahat", &[("x", "a\"}\n{\\")]);
        let mut names: Vec<String> = fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            ["broker.1.log", "broker.2.log", "broker.3.log", "broker.log"]
        );
        let last = fs::read_to_string(folder.join("broker.log")).unwrap();
        assert_eq!(last.lines().count(), 1);
        assert!(
            last.ends_with(",\"event\":\"jahat\",\"x\":\"a\\\"}\\u000a{\\\\\"}\n"),
            "{last}"
        );
        let older = fs::read_to_string(folder.join("broker.1.log")).unwrap();
        assert!(older.contains("\"n\":\"9\""), "{older}");
        fs::remove_dir_all(&folder).unwrap();
    }
}
