//! Native pembuat font dan `Typeface` (P2-07), supaya peta font sistem bisa tersusun saat
//! bind application.
//!
//! shortcut: yang disimpan hanya susunannya: bobot, gaya, dan isi tiap keluarga. Berkas
//! font belum dibaca; pengukuran dan penggambaran teks dikerjakan di P2-08.

use super::Exec;
use super::thread::Cx;
use crate::heap::ObjRef;

#[derive(Debug, Clone, Copy)]
struct Style {
    weight: u32,
    italic: bool,
}

enum Item {
    /// `Font$Builder`, yang belum memegang apa pun.
    FontBuilder,
    Font(Style),
    /// `FontFamily$Builder`, berisi handle font.
    FamilyBuilder(Vec<u64>),
    Family(Vec<u64>),
    Typeface(Style),
}

/// Handle adalah nomor urut mulai 1. shortcut: tidak pernah dibebaskan.
#[derive(Default)]
pub(crate) struct Fonts {
    items: Vec<Item>,
}

impl Fonts {
    fn add(&mut self, item: Item) -> u64 {
        self.items.push(item);
        self.items.len() as u64
    }

    fn get(&mut self, handle: u64) -> Option<&mut Item> {
        self.items
            .get_mut(usize::try_from(handle).ok()?.checked_sub(1)?)
    }

    /// Gaya sebuah `Typeface`; yang tidak dikenal dianggap biasa.
    fn style(&mut self, handle: u64) -> Style {
        match self.get(handle) {
            Some(Item::Typeface(style)) => *style,
            _ => Style {
                weight: 400,
                italic: false,
            },
        }
    }

    /// Gaya font pertama di keluarga pertama.
    fn first_style(&mut self, families: &[u64]) -> Style {
        let font = match families.first().and_then(|&family| self.get(family)) {
            Some(Item::Family(fonts)) => fonts.first().copied(),
            _ => None,
        };
        match font.and_then(|font| self.get(font)) {
            Some(Item::Font(style)) => *style,
            _ => self.style(0),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum FontCall {
    FontBuilder,
    Font,
    FamilyBuilder,
    AddFont,
    Family,
    FromArray,
    /// `Typeface.nativeCreateFromTypeface`: gaya dari `Typeface.BOLD` dan `ITALIC`.
    FromTypeface,
    /// `nativeCreateFromTypefaceWithExactStyle` dan `nativeCreateWeightAlias`.
    Exact,
    Alias,
    Style,
    Weight,
    /// `nativeGet*Release*`: alamatnya hanya disimpan `NativeAllocationRegistry`.
    Release,
    Nothing,
    /// `Font.nGetPackedStyle`: bobot di 16 bit bawah, italic di bit 16.
    PackedStyle,
}

macro_rules! natives {
    ($(($class:literal, $name:literal, $native:ident)),* $(,)?) => {
        &[$((concat!("Landroid/graphics/", $class, ";.", $name), FontCall::$native)),*]
    };
}

pub(super) const NATIVES: &[(&str, FontCall)] = natives![
    ("fonts/Font$Builder", "nInitBuilder:()J", FontBuilder),
    ("fonts/Font$Builder", "nAddAxis:(JIF)V", Nothing),
    (
        "fonts/Font$Builder",
        "nBuild:(JLjava/nio/ByteBuffer;Ljava/lang/String;Ljava/lang/String;IZI)J",
        Font
    ),
    ("fonts/Font", "nGetReleaseNativeFont:()J", Release),
    ("fonts/Font", "nGetPackedStyle:(J)I", PackedStyle),
    (
        "fonts/FontFamily$Builder",
        "nInitBuilder:()J",
        FamilyBuilder
    ),
    ("fonts/FontFamily$Builder", "nAddFont:(JJ)V", AddFont),
    (
        "fonts/FontFamily$Builder",
        "nBuild:(JLjava/lang/String;IZZI)J",
        Family
    ),
    (
        "fonts/FontFamily$Builder",
        "nGetReleaseNativeFamily:()J",
        Release
    ),
    ("Typeface", "nativeGetReleaseFunc:()J", Release),
    ("Typeface", "nativeCreateFromArray:([JJII)J", FromArray),
    ("Typeface", "nativeCreateFromTypeface:(JI)J", FromTypeface),
    (
        "Typeface",
        "nativeCreateFromTypefaceWithExactStyle:(JIZ)J",
        Exact
    ),
    ("Typeface", "nativeCreateWeightAlias:(JI)J", Alias),
    ("Typeface", "nativeGetStyle:(J)I", Style),
    ("Typeface", "nativeGetWeight:(J)I", Weight),
    ("Typeface", "nativeSetDefault:(J)V", Nothing),
    (
        "Typeface",
        "nativeRegisterGenericFamily:(Ljava/lang/String;J)V",
        Nothing
    ),
    (
        "Typeface",
        "nativeForceSetStaticFinalField:(Ljava/lang/String;Landroid/graphics/Typeface;)V",
        Nothing
    ),
    ("Typeface", "nativeAddFontCollections:(J)V", Nothing),
];

impl Cx<'_, '_, '_, '_> {
    /// Semuanya static; `long` mengisi dua kata.
    pub(super) fn font_native(
        &mut self,
        native: FontCall,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let long = |at: usize| u64::from(word(at)) | u64::from(word(at + 1)) << 32;
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let number = |value: u64| Ok((value, ObjRef::NULL));
        match native {
            FontCall::Nothing => number(0),
            FontCall::Release => number(1),
            FontCall::PackedStyle => {
                let Some(Item::Font(style)) = self.fonts().get(long(0)) else {
                    return self.verify_error("handle Font tidak dikenal");
                };
                number(u64::from(style.weight | u32::from(style.italic) << 16))
            }
            FontCall::FontBuilder => number(self.fonts().add(Item::FontBuilder)),
            // builder, buffer, path, locale, weight, italic, indeks TTC.
            FontCall::Font => {
                let style = Style {
                    weight: word(5),
                    italic: word(6) != 0,
                };
                number(self.fonts().add(Item::Font(style)))
            }
            FontCall::FamilyBuilder => number(self.fonts().add(Item::FamilyBuilder(Vec::new()))),
            FontCall::AddFont => {
                if let Some(Item::FamilyBuilder(fonts)) = self.fonts().get(long(0)) {
                    fonts.push(long(2));
                }
                number(0)
            }
            FontCall::Family => {
                let fonts = match self.fonts().get(long(0)) {
                    Some(Item::FamilyBuilder(fonts)) => std::mem::take(fonts),
                    _ => return self.verify_error("handle FontFamily.Builder tidak dikenal"),
                };
                number(self.fonts().add(Item::Family(fonts)))
            }
            // keluarga, fallback, bobot, italic. Bobot atau italic -1 diambil dari font.
            FontCall::FromArray => {
                let array = object(0);
                let mut families = Vec::new();
                if !array.is_null() {
                    for index in 0..self.vm().array_length_of(array) {
                        let slot = self.vm().element(array, index as i32);
                        let (at, ty) = self.check(slot)?;
                        families.push(self.vm().read_raw(array, at, ty));
                    }
                }
                let first = self.fonts().first_style(&families);
                let (weight, italic) = (word(3) as i32, word(4) as i32);
                let style = Style {
                    weight: u32::try_from(weight).unwrap_or(first.weight),
                    italic: match italic {
                        -1 => first.italic,
                        italic => italic != 0,
                    },
                };
                number(self.fonts().add(Item::Typeface(style)))
            }
            FontCall::FromTypeface | FontCall::Exact | FontCall::Alias => {
                let base = self.fonts().style(long(0));
                let style = match native {
                    // Bold menambah 300, seperti minikin.
                    FontCall::FromTypeface => Style {
                        weight: match word(2) & 1 {
                            0 => base.weight,
                            _ => (base.weight + 300).min(1000),
                        },
                        italic: word(2) & 2 != 0,
                    },
                    FontCall::Exact => Style {
                        weight: word(2),
                        italic: word(3) != 0,
                    },
                    _ => Style {
                        weight: word(2),
                        italic: base.italic,
                    },
                };
                number(self.fonts().add(Item::Typeface(style)))
            }
            FontCall::Style => {
                let style = self.fonts().style(long(0));
                let bold = u64::from(style.weight >= 600);
                number(bold | u64::from(style.italic) << 1)
            }
            FontCall::Weight => number(self.fonts().style(long(0)).weight.into()),
        }
    }

    fn fonts(&mut self) -> &mut Fonts {
        &mut self.vm().machine.fonts
    }
}
