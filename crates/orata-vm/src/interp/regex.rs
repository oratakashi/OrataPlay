//! Native `java.util.regex` (`PatternNative` dan `MatcherNative`) di atas `fancy-regex`
//! (P2-07). Di Android yang mengerjakannya ICU.
//!
//! shortcut: perbedaan dengan ICU yang diketahui: `$` tanpa `MULTILINE` hanya cocok di akhir
//! (bukan sebelum baris baru penutup), `useTransparentBounds` dan `useAnchoringBounds`
//! diabaikan, `requireEnd` selalu `false`, dan pattern serta matcher tidak pernah dibebaskan.

use std::collections::HashMap;
use std::sync::Arc;

use fancy_regex::Regex;

use super::Exec;
use super::thread::Cx;
use crate::heap::ObjRef;
use crate::vm::VmError;

// Bit `java.util.regex.Pattern`.
const CASE_INSENSITIVE: u32 = 2;
const COMMENTS: u32 = 4;
const MULTILINE: u32 = 8;
const LITERAL: u32 = 16;
const DOTALL: u32 = 32;

/// Satu pattern, dalam tiga cara pakai.
struct Pattern {
    find: Regex,
    /// `lookingAt`: harus mulai di awal region.
    start: Regex,
    /// `matches`: harus mencakup seluruh region.
    whole: Regex,
}

impl Pattern {
    fn new(source: &str, flags: u32) -> Result<Self, String> {
        let mut body = match flags & LITERAL {
            0 => unquote(source),
            _ => fancy_regex::escape(source).into_owned(),
        };
        let mut set = String::new();
        for (flag, letter) in [
            (CASE_INSENSITIVE, 'i'),
            (MULTILINE, 'm'),
            (DOTALL, 's'),
            (COMMENTS, 'x'),
        ] {
            if flags & flag != 0 {
                set.push(letter);
            }
        }
        // Komentar di baris terakhir tidak boleh menelan kurung penutup di bawah.
        if flags & COMMENTS != 0 {
            body.push('\n');
        }
        let set = match set.is_empty() {
            true => set,
            false => format!("(?{set})"),
        };
        let build = |text: String| Regex::new(&text).map_err(|error| error.to_string());
        Ok(Self {
            find: build(format!("{set}{body}"))?,
            start: build(format!("{set}\\A(?:{body})"))?,
            whole: build(format!("{set}\\A(?:{body})\\z"))?,
        })
    }

    fn groups(&self) -> usize {
        self.find.captures_len() - 1
    }
}

/// `\Q...\E` milik Java dan ICU menjadi karakter yang di-escape satu per satu.
fn unquote(source: &str) -> String {
    let mut text = String::new();
    let mut rest = source;
    while let Some(at) = rest.find('\\') {
        text.push_str(&rest[..at]);
        let escape = &rest[at..];
        if let Some(quoted) = escape.strip_prefix("\\Q") {
            let (quoted, after) = quoted.split_once("\\E").unwrap_or((quoted, ""));
            text.push_str(&fancy_regex::escape(quoted));
            rest = after;
        } else {
            // Escape lain utuh, termasuk `\\` yang diikuti `Q`.
            let length = 1 + escape[1..].chars().next().map_or(0, char::len_utf8);
            text.push_str(&escape[..length]);
            rest = &escape[length..];
        }
    }
    text.push_str(rest);
    text
}

#[derive(Clone, Copy)]
enum Anchor {
    None,
    Start,
    Whole,
}

struct Matcher {
    pattern: Arc<Pattern>,
    /// Hanya region-nya, supaya `^` dan `$` menempel di batas region.
    text: String,
    /// Posisi awal region, dalam satuan UTF-16.
    from: u32,
    /// Posisi UTF-16 (relatif terhadap region) tiap byte `text`, ditambah satu di ujung.
    units: Vec<u32>,
    /// Tempat `findNext` melanjutkan, dalam byte. `None` kalau sudah habis.
    next: Option<usize>,
    hit_end: bool,
}

impl Matcher {
    fn new(pattern: Arc<Pattern>) -> Self {
        let mut matcher = Self {
            pattern,
            text: String::new(),
            from: 0,
            units: Vec::new(),
            next: None,
            hit_end: false,
        };
        matcher.set_input(&[], 0);
        matcher
    }

    /// `region` adalah bagian input yang berlaku, mulai di posisi `from`.
    fn set_input(&mut self, region: &[u16], from: u32) {
        // Surrogate tanpa pasangan menjadi U+FFFD, yang panjangnya sama: satu satuan.
        self.text = String::from_utf16_lossy(region);
        self.from = from;
        self.units = vec![0; self.text.len() + 1];
        let mut unit = 0;
        for (at, c) in self.text.char_indices() {
            self.units[at..at + c.len_utf8()].fill(unit);
            unit += c.len_utf16() as u32;
        }
        self.units[self.text.len()] = unit;
        self.next = Some(0);
        self.hit_end = false;
    }

    /// Byte pertama yang posisi UTF-16 absolutnya tidak kurang dari `at`.
    fn byte_of(&self, at: u32) -> usize {
        let wanted = at.saturating_sub(self.from);
        self.units
            .partition_point(|&unit| unit < wanted)
            .min(self.text.len())
    }

    /// Mencari mulai byte `at`. Yang ketemu ditulis ke `offsets` sebagai pasangan awal dan
    /// akhir tiap grup.
    fn search(&mut self, anchor: Anchor, at: usize, offsets: &mut [i32]) -> Result<bool, String> {
        let regex = match anchor {
            Anchor::None => &self.pattern.find,
            Anchor::Start => &self.pattern.start,
            Anchor::Whole => &self.pattern.whole,
        };
        let found = regex
            .captures_from_pos(&self.text, at)
            .map_err(|error| error.to_string())?;
        let Some(found) = found else {
            self.next = None;
            self.hit_end = true;
            return Ok(false);
        };
        let position = |byte: usize| (self.from + self.units[byte]) as i32;
        for (group, pair) in offsets.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let (start, end) = found
                .get(group)
                .map_or((-1, -1), |m| (position(m.start()), position(m.end())));
            pair.copy_from_slice(&[start, end]);
        }
        let (start, end) = found.get(0).map_or((at, at), |m| (m.start(), m.end()));
        self.hit_end = end == self.text.len();
        // Temuan kosong digeser satu karakter, supaya tidak terulang.
        self.next = match (start == end, self.text[end..].chars().next()) {
            (false, _) => Some(end),
            (true, Some(c)) => Some(end + c.len_utf8()),
            (true, None) => None,
        };
        Ok(true)
    }
}

#[derive(Default)]
pub(crate) struct Regexes {
    patterns: Vec<Arc<Pattern>>,
    /// Pattern yang sama tidak disusun dua kali.
    compiled: HashMap<(String, u32), u64>,
    matchers: Vec<Matcher>,
}

impl Regexes {
    /// Handle pattern; 0 tidak pernah dipakai.
    fn compile(&mut self, source: &str, flags: u32) -> Result<u64, String> {
        let key = (source.to_owned(), flags);
        if let Some(&handle) = self.compiled.get(&key) {
            return Ok(handle);
        }
        self.patterns.push(Arc::new(Pattern::new(source, flags)?));
        let handle = self.patterns.len() as u64;
        self.compiled.insert(key, handle);
        Ok(handle)
    }

    fn pattern(&self, handle: u64) -> Option<&Arc<Pattern>> {
        self.patterns
            .get(usize::try_from(handle).ok()?.checked_sub(1)?)
    }

    fn matcher(&mut self, handle: u64) -> Option<&mut Matcher> {
        self.matchers
            .get_mut(usize::try_from(handle).ok()?.checked_sub(1)?)
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum RegexCall {
    Compile,
    OpenMatcher,
    GroupIndex,
    /// `NativeAllocationRegistry` hanya menyimpan alamatnya.
    Finalizer,
    SetInput,
    Find,
    FindNext,
    LookingAt,
    Matches,
    GroupCount,
    HitEnd,
    /// `requireEnd`, `useTransparentBounds`, dan `useAnchoringBounds`.
    Nothing,
}

macro_rules! natives {
    ($(($class:literal, $name:literal, $native:ident)),* $(,)?) => {
        &[$((concat!("Lcom/android/icu/util/regex/", $class, ";.", $name), RegexCall::$native)),*]
    };
}

pub(super) const NATIVES: &[(&str, RegexCall)] = natives![
    (
        "PatternNative",
        "compileImpl:(Ljava/lang/String;I)J",
        Compile
    ),
    ("PatternNative", "openMatcherImpl:(J)J", OpenMatcher),
    (
        "PatternNative",
        "getMatchedGroupIndexImpl:(JLjava/lang/String;)I",
        GroupIndex
    ),
    ("PatternNative", "getNativeFinalizer:()J", Finalizer),
    ("MatcherNative", "getNativeFinalizer:()J", Finalizer),
    (
        "MatcherNative",
        "setInputImpl:(JLjava/lang/String;II)V",
        SetInput
    ),
    ("MatcherNative", "findImpl:(JI[I)Z", Find),
    ("MatcherNative", "findNextImpl:(J[I)Z", FindNext),
    ("MatcherNative", "lookingAtImpl:(J[I)Z", LookingAt),
    ("MatcherNative", "matchesImpl:(J[I)Z", Matches),
    ("MatcherNative", "groupCountImpl:(J)I", GroupCount),
    ("MatcherNative", "hitEndImpl:(J)Z", HitEnd),
    ("MatcherNative", "requireEndImpl:(J)Z", Nothing),
    ("MatcherNative", "useTransparentBoundsImpl:(JZ)V", Nothing),
    ("MatcherNative", "useAnchoringBoundsImpl:(JZ)V", Nothing),
];

impl Cx<'_, '_, '_, '_> {
    /// Semuanya static: argumen pertama `long`, di kata 0 dan 1.
    pub(super) fn regex_native(
        &mut self,
        native: RegexCall,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let handle = u64::from(word(0)) | u64::from(word(1)) << 32;
        let number = |value: u64| Ok((value, ObjRef::NULL));
        match native {
            RegexCall::Compile => {
                let source = String::from_utf16_lossy(&self.units(object(0))?);
                let compiled = self.vm().machine.regexes.compile(&source, word(1));
                match compiled {
                    Ok(handle) => number(handle),
                    // shortcut: induk `PatternSyntaxException`, yang butuh field-nya sendiri.
                    Err(why) => Err(self.throw("Ljava/lang/IllegalArgumentException;", Some(why))),
                }
            }
            RegexCall::OpenMatcher => {
                let regexes = &mut self.vm().machine.regexes;
                match regexes.pattern(handle).cloned() {
                    Some(pattern) => {
                        regexes.matchers.push(Matcher::new(pattern));
                        number(regexes.matchers.len() as u64)
                    }
                    None => self.verify_error("handle pattern tidak dikenal"),
                }
            }
            RegexCall::GroupIndex => {
                let name = String::from_utf16_lossy(&self.units(object(2))?);
                let index = self.vm().machine.regexes.pattern(handle).and_then(|p| {
                    p.find
                        .capture_names()
                        .position(|known| known == Some(name.as_str()))
                });
                number(index.map_or(u64::from(u32::MAX), |index| index as u64))
            }
            RegexCall::Finalizer => number(1),
            RegexCall::Nothing => number(0),
            RegexCall::SetInput => {
                let input = self.units(object(2))?;
                let (from, to) = (word(3) as usize, word(4) as usize);
                let Some(region) = input.get(from..to) else {
                    return Err(self.throw("Ljava/lang/IndexOutOfBoundsException;", None));
                };
                if let Some(matcher) = self.vm().machine.regexes.matcher(handle) {
                    matcher.set_input(region, from as u32);
                }
                number(0)
            }
            RegexCall::GroupCount | RegexCall::HitEnd => {
                let Some(matcher) = self.vm().machine.regexes.matcher(handle) else {
                    return self.verify_error("handle matcher tidak dikenal");
                };
                number(match native {
                    RegexCall::GroupCount => matcher.pattern.groups() as u64,
                    _ => matcher.hit_end.into(),
                })
            }
            RegexCall::Find | RegexCall::FindNext | RegexCall::LookingAt | RegexCall::Matches => {
                // `findImpl` punya `startIndex` sebelum `offsets`.
                let offsets = object(match native {
                    RegexCall::Find => 3,
                    _ => 2,
                });
                if offsets.is_null() {
                    return Err(self.raise(VmError::NullPointer));
                }
                let mut found = vec![-1; self.vm().array_length_of(offsets) as usize];
                let Some(matcher) = self.vm().machine.regexes.matcher(handle) else {
                    return self.verify_error("handle matcher tidak dikenal");
                };
                let result = match native {
                    RegexCall::Find => {
                        let at = matcher.byte_of(word(2));
                        matcher.search(Anchor::None, at, &mut found)
                    }
                    RegexCall::FindNext => match matcher.next {
                        Some(at) => matcher.search(Anchor::None, at, &mut found),
                        None => Ok(false),
                    },
                    RegexCall::LookingAt => matcher.search(Anchor::Start, 0, &mut found),
                    _ => matcher.search(Anchor::Whole, 0, &mut found),
                };
                match result {
                    Ok(false) => number(0),
                    Ok(true) => {
                        for (index, value) in (0..).zip(found) {
                            let slot = self.vm().element(offsets, index);
                            let (at, ty) = self.check(slot)?;
                            self.vm()
                                .write_raw(offsets, at, ty, u64::from(value as u32));
                        }
                        number(1)
                    }
                    // Batas backtracking terlampaui.
                    Err(why) => Err(self.throw("Ljava/lang/IllegalStateException;", Some(why))),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Anchor, Matcher, Regexes};

    fn matcher(pattern: &str, flags: u32, input: &str) -> Matcher {
        let mut regexes = Regexes::default();
        let handle = regexes.compile(pattern, flags).unwrap();
        let mut matcher = Matcher::new(regexes.pattern(handle).unwrap().clone());
        matcher.set_input(&input.encode_utf16().collect::<Vec<_>>(), 10);
        matcher
    }

    fn all(matcher: &mut Matcher) -> Vec<(i32, i32)> {
        let mut found = Vec::new();
        while let Some(at) = matcher.next {
            let mut pair = [0; 2];
            if !matcher.search(Anchor::None, at, &mut pair).unwrap() {
                break;
            }
            found.push((pair[0], pair[1]));
        }
        found
    }

    #[test]
    fn positions_are_utf16_and_offset_by_the_region() {
        // Emoji dua satuan UTF-16, empat byte UTF-8.
        let mut found = matcher("b+", 0, "\u{1F600}abb");
        assert_eq!(all(&mut found), [(13, 15)]);
        assert_eq!(found.byte_of(13), 5);
    }

    #[test]
    fn empty_matches_advance_like_java() {
        assert_eq!(
            all(&mut matcher("a*", 0, "aab")),
            [(10, 12), (12, 12), (13, 13)]
        );
    }

    #[test]
    fn whole_match_backreference_and_flags() {
        let mut offsets = [0; 4];
        let mut found = matcher(r"(\w)\1 # ganda", 2 | 4, "Aa");
        assert!(found.search(Anchor::Whole, 0, &mut offsets).unwrap());
        assert_eq!(offsets, [10, 12, 10, 11]);
        assert!(
            !matcher("a", 0, "ab")
                .search(Anchor::Whole, 0, &mut [])
                .unwrap()
        );
        assert!(
            matcher("a.b", 16, "a.b")
                .search(Anchor::Start, 0, &mut [])
                .unwrap()
        );
        assert!(Regexes::default().compile("(", 0).is_err());
        assert!(
            matcher(r"\\Q\Q.*\E+", 0, r"\Q.*.*")
                .search(Anchor::Start, 0, &mut [])
                .unwrap()
        );
    }
}
