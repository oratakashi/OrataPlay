//! Aturan nama dan descriptor dari spesifikasi DEX.

use crate::mutf8::DexString;

/// Jenis descriptor tipe yang sah.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TypeKind {
    Void,
    Primitive(u8),
    Class,
    Array,
}

impl TypeKind {
    pub(crate) fn of(descriptor: &DexString<'_>) -> Option<Self> {
        let bytes = descriptor.as_bytes();
        match bytes {
            b"V" => Some(Self::Void),
            [byte @ (b'Z' | b'B' | b'S' | b'C' | b'I' | b'J' | b'F' | b'D')] => {
                Some(Self::Primitive(*byte))
            }
            [b'L', ..] => is_class(descriptor, 0).then_some(Self::Class),
            [b'[', ..] => {
                let dimensions = bytes.iter().take_while(|byte| **byte == b'[').count();
                let element = bytes.get(dimensions..)?;
                let valid = match element {
                    [b'Z' | b'B' | b'S' | b'C' | b'I' | b'J' | b'F' | b'D'] => true,
                    [b'L', ..] => is_class(descriptor, dimensions),
                    _ => false,
                };
                (dimensions <= 255 && valid).then_some(Self::Array)
            }
            _ => None,
        }
    }

    /// Huruf yang mewakili tipe ini di shorty.
    pub(crate) fn shorty(self) -> u8 {
        match self {
            Self::Void => b'V',
            Self::Primitive(byte) => byte,
            Self::Class | Self::Array => b'L',
        }
    }

    /// Jumlah register yang dipakai satu argumen bertipe ini.
    pub(crate) fn words(self) -> u32 {
        match self {
            Self::Primitive(b'J' | b'D') => 2,
            _ => 1,
        }
    }
}

/// `L` lalu segmen dipisah `/`, ditutup `;`, mulai dari karakter ke-`skip`.
fn is_class(descriptor: &DexString<'_>, skip: usize) -> bool {
    let mut segment_empty = true;
    let mut chars = descriptor.chars().skip(skip.saturating_add(1));
    while let Some(c) = chars.next() {
        match c {
            Some(';') => return !segment_empty && chars.next().is_none(),
            Some('/') if segment_empty => return false,
            Some('/') => segment_empty = true,
            Some(c) if is_simple_name_char(c) => segment_empty = false,
            _ => return false,
        }
    }
    false
}

/// Nama field atau method. Nama khusus seperti `<init>` hanya sah untuk method.
pub(crate) fn is_member_name(name: &DexString<'_>) -> bool {
    !name.as_bytes().is_empty() && name.chars().all(|c| c.is_some_and(is_simple_name_char))
}

fn is_simple_name_char(c: char) -> bool {
    matches!(c,
        'A'..='Z' | 'a'..='z' | '0'..='9' | '$' | '-' | '_'
        // Spasi sah sejak DEX 040. Di versi lama tidak berbahaya, jadi tidak dibedakan.
        | ' ' | '\u{a0}'..='\u{200a}' | '\u{2010}'..='\u{2027}' | '\u{202f}'..='\u{d7ff}'
        | '\u{e000}'..='\u{ffef}' | '\u{10000}'..='\u{10ffff}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::Reader;

    fn with<T>(text: &str, check: impl Fn(&DexString<'_>) -> T) -> T {
        assert!(text.len() < 128 && text.chars().all(|c| c != '\0' && c <= '\u{ffff}'));
        let mut bytes = vec![u8::try_from(text.chars().count()).unwrap()];
        bytes.extend_from_slice(text.as_bytes());
        bytes.push(0);
        check(&DexString::read(&mut Reader::new(&bytes, 0)).unwrap())
    }

    #[test]
    fn descriptors() {
        for (text, kind) in [
            ("V", TypeKind::Void),
            ("J", TypeKind::Primitive(b'J')),
            ("La;", TypeKind::Class),
            ("Ljava/lang/String;", TypeKind::Class),
            ("Lé/-$$Lambda$1;", TypeKind::Class),
            ("[[I", TypeKind::Array),
            ("[La/B;", TypeKind::Array),
        ] {
            assert_eq!(with(text, TypeKind::of), Some(kind), "{text}");
        }
        for text in [
            "", "X", "II", "L;", "La", "La;b", "L/a;", "La//b;", "La/;", "La.b;", "[", "[V", "[[",
        ] {
            assert_eq!(with(text, TypeKind::of), None, "{text}");
        }
    }

    #[test]
    fn member_names() {
        assert!(with("access$000", is_member_name));
        assert!(with("nama dengan spasi", is_member_name));
        for text in ["", "a.b", "a;", "a/b", "[a", "<init>"] {
            assert!(!with(text, is_member_name), "{text}");
        }
    }
}
