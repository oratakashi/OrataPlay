//! Properti `RenderNode` (P2-07). `View` membaca balik yang ditulisnya, jadi disimpan di sini.
//!
//! shortcut: belum ada display list dan gambar (P2-08), dan node tidak pernah dibebaskan.

use std::collections::HashMap;

use super::Exec;
use super::thread::Cx;
use crate::heap::ObjRef;

#[derive(Debug, Clone, Copy)]
pub(super) enum NodeCall {
    Create,
    /// Nilai menjadi `true` kalau berubah. Argumen kedua: nilai awalnya.
    Set(&'static str, u32),
    Get(&'static str, u32),
    /// `false` kalau ada translasi, rotasi, atau skala.
    IdentityMatrix,
}

const ZERO: u32 = 0;
const ONE: u32 = 1.0_f32.to_bits();

macro_rules! properties {
    ($(($name:literal, $ty:literal, $default:expr)),* $(,)?) => {
        &[
            ("Landroid/graphics/RenderNode;.nCreate:(Ljava/lang/String;)J", NodeCall::Create),
            ("Landroid/graphics/RenderNode;.nHasIdentityMatrix:(J)Z", NodeCall::IdentityMatrix),
            $(
                (
                    concat!("Landroid/graphics/RenderNode;.nSet", $name, ":(J", $ty, ")Z"),
                    NodeCall::Set($name, $default),
                ),
                (
                    concat!("Landroid/graphics/RenderNode;.nGet", $name, ":(J)", $ty),
                    NodeCall::Get($name, $default),
                ),
            )*
        ]
    };
}

pub(super) const NATIVES: &[(&str, NodeCall)] = properties![
    ("Alpha", "F", ONE),
    ("ScaleX", "F", ONE),
    ("ScaleY", "F", ONE),
    ("TranslationX", "F", ZERO),
    ("TranslationY", "F", ZERO),
    ("TranslationZ", "F", ZERO),
    ("Elevation", "F", ZERO),
    ("Rotation", "F", ZERO),
    ("RotationX", "F", ZERO),
    ("RotationY", "F", ZERO),
    ("PivotX", "F", ZERO),
    ("PivotY", "F", ZERO),
    ("ClipToBounds", "Z", 1),
    ("ClipToOutline", "Z", ZERO),
    ("LayerType", "I", ZERO),
];

/// Handle adalah nomor urut mulai 1.
#[derive(Default)]
pub(crate) struct Nodes(Vec<HashMap<&'static str, u32>>);

impl Cx<'_, '_, '_, '_> {
    /// Semuanya static: handle `long` di kata 0 dan 1, nilai di kata 2.
    pub(super) fn node_native(
        &mut self,
        native: NodeCall,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let number = |value: u64| Ok((value, ObjRef::NULL));
        let handle = (u64::from(word(0)) | u64::from(word(1)) << 32) as usize;
        let nodes = &mut self.vm().machine.nodes.0;
        if let NodeCall::Create = native {
            nodes.push(HashMap::new());
            return number(nodes.len() as u64);
        }
        let Some(node) = nodes.get_mut(handle.wrapping_sub(1)) else {
            return self.verify_error("handle RenderNode tidak dikenal");
        };
        match native {
            NodeCall::Set(name, default) => {
                let old = node.insert(name, word(2)).unwrap_or(default);
                number((old != word(2)).into())
            }
            NodeCall::Get(name, default) => number((*node.get(name).unwrap_or(&default)).into()),
            NodeCall::IdentityMatrix => {
                let moved = node.iter().any(|(name, &value)| {
                    let resting = match *name {
                        "ScaleX" | "ScaleY" => ONE,
                        "TranslationX" | "TranslationY" | "Rotation" | "RotationX"
                        | "RotationY" => ZERO,
                        _ => return false,
                    };
                    value != resting
                });
                number((!moved).into())
            }
            NodeCall::Create => number(0),
        }
    }
}
