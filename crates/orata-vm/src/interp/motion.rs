//! Native `MotionEvent` (P2-09): satu pointer tanpa riwayat, cukup untuk mouse.
//!
//! shortcut: tanpa batch, split banyak pointer, dan transformasi matrix.

use super::Exec;
use super::thread::Cx;
use crate::heap::ObjRef;

#[derive(Debug, Clone, Copy)]
pub(super) enum MotionCall {
    Initialize,
    Copy,
    Dispose,
    Get(Field),
    Set(Field),
    GetTime(Time),
    SetDownTime,
    Offset,
    OffsetX,
    OffsetY,
    PointerCount,
    PointerId,
    FindPointer,
    ToolType,
    Axis {
        raw: bool,
    },
    Coords,
    Properties,
    IsTouch,
    /// Posisi kursor mouse, sumbu 0 atau 1. `ViewGroup` mencari view di bawah mouse dari sini.
    Cursor(u32),
    /// Nilai tetap: yang tidak disimpan.
    Constant(u32),
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Field {
    Device,
    Source,
    Display,
    Action,
    Flags,
    Edge,
    Meta,
    Buttons,
    ActionButton,
}

const FIELDS: usize = 9;

#[derive(Debug, Clone, Copy)]
pub(super) enum Time {
    Down,
    Event,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Motion {
    fields: [i32; FIELDS],
    /// Ditambahkan ke posisi mentah; diubah `offsetLocation`.
    offset: (f32, f32),
    down_time: u64,
    event_time: u64,
    id: i32,
    tool: i32,
    /// Posisi mentah, tekanan, dan ukuran.
    x: f32,
    y: f32,
    pressure: f32,
    size: f32,
    /// `AXIS_VSCROLL`, dalam takik roda.
    scroll: f32,
}

macro_rules! motion {
    ($($method:literal => $call:expr,)+) => {
        &[$((concat!("Landroid/view/MotionEvent;.", $method), $call),)+]
    };
}

use MotionCall::*;

pub(super) const NATIVES: &[(&str, MotionCall)] = motion! {
    "nativeInitialize:(JIIIIIIIIIFFFFJJI[Landroid/view/MotionEvent$PointerProperties;[Landroid/view/MotionEvent$PointerCoords;)J" => Initialize,
    "nativeCopy:(JJZ)J" => Copy,
    "nativeDispose:(J)V" => Dispose,
    "nativeGetDeviceId:(J)I" => Get(Field::Device),
    "nativeGetSource:(J)I" => Get(Field::Source),
    "nativeSetSource:(JI)V" => Set(Field::Source),
    "nativeGetDisplayId:(J)I" => Get(Field::Display),
    "nativeSetDisplayId:(JI)V" => Set(Field::Display),
    "nativeGetAction:(J)I" => Get(Field::Action),
    "nativeSetAction:(JI)V" => Set(Field::Action),
    "nativeGetFlags:(J)I" => Get(Field::Flags),
    "nativeSetFlags:(JI)V" => Set(Field::Flags),
    "nativeGetEdgeFlags:(J)I" => Get(Field::Edge),
    "nativeSetEdgeFlags:(JI)V" => Set(Field::Edge),
    "nativeGetMetaState:(J)I" => Get(Field::Meta),
    "nativeGetButtonState:(J)I" => Get(Field::Buttons),
    "nativeSetButtonState:(JI)V" => Set(Field::Buttons),
    "nativeGetActionButton:(J)I" => Get(Field::ActionButton),
    "nativeSetActionButton:(JI)V" => Set(Field::ActionButton),
    "nativeGetDownTimeNanos:(J)J" => GetTime(Time::Down),
    "nativeSetDownTimeNanos:(JJ)V" => SetDownTime,
    "nativeGetEventTimeNanos:(JI)J" => GetTime(Time::Event),
    "nativeOffsetLocation:(JFF)V" => Offset,
    "nativeGetRawXOffset:(J)F" => OffsetX,
    "nativeGetRawYOffset:(J)F" => OffsetY,
    "nativeGetPointerCount:(J)I" => PointerCount,
    "nativeGetPointerId:(JI)I" => PointerId,
    "nativeFindPointerIndex:(JI)I" => FindPointer,
    "nativeGetToolType:(JI)I" => ToolType,
    "nativeGetAxisValue:(JIII)F" => Axis { raw: false },
    "nativeGetRawAxisValue:(JIII)F" => Axis { raw: true },
    "nativeGetPointerCoords:(JIILandroid/view/MotionEvent$PointerCoords;)V" => Coords,
    "nativeGetPointerProperties:(JILandroid/view/MotionEvent$PointerProperties;)V" => Properties,
    "nativeIsTouchEvent:(J)Z" => IsTouch,
    "nativeSetCursorPosition:(JFF)V" => Constant(0),
    "nativeGetXCursorPosition:(J)F" => Cursor(0),
    "nativeGetYCursorPosition:(J)F" => Cursor(1),
    "nativeGetXPrecision:(J)F" => Constant(1.0_f32.to_bits()),
    "nativeGetYPrecision:(J)F" => Constant(1.0_f32.to_bits()),
    "nativeGetHistorySize:(J)I" => Constant(0),
    "nativeGetClassification:(J)I" => Constant(0),
    "nativeGetSurfaceRotation:(J)I" => Constant(0),
    "nativeGetId:(J)I" => Constant(0),
};

const COORDS: &str = "Landroid/view/MotionEvent$PointerCoords;";
/// `MotionEvent.AXIS_VSCROLL`.
const VSCROLL: u32 = 9;
const PROPERTIES: &str = "Landroid/view/MotionEvent$PointerProperties;";

impl Cx<'_, '_, '_, '_> {
    pub(super) fn motion_native(
        &mut self,
        call: MotionCall,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let long = |at: usize| u64::from(word(at)) | u64::from(word(at + 1)) << 32;
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let number = |value: u64| Ok((value, ObjRef::NULL));
        let float = |value: f32| Ok((u64::from(value.to_bits()), ObjRef::NULL));

        if let Initialize = call {
            let mut motion = Motion {
                down_time: long(15),
                event_time: long(17),
                offset: (f32::from_bits(word(11)), f32::from_bits(word(12))),
                ..Motion::default()
            };
            let fields = [2, 3, 4, 5, 6, 7, 8, 9].map(|at| word(at) as i32);
            motion.fields[..fields.len()].copy_from_slice(&fields);
            let properties = self.first(object(20))?;
            motion.id = self.int_field(properties, PROPERTIES, "id")? as i32;
            motion.tool = self.int_field(properties, PROPERTIES, "toolType")? as i32;
            let coords = self.first(object(21))?;
            motion.x = self.float_field(coords, "x")?;
            motion.y = self.float_field(coords, "y")?;
            motion.pressure = self.float_field(coords, "pressure")?;
            motion.size = self.float_field(coords, "size")?;
            motion.scroll = self.packed_axis(coords, VSCROLL)?;
            return number(self.store_motion(long(0), motion));
        }
        if let Copy = call {
            let source = *self.motion(long(2))?;
            return number(self.store_motion(long(0), source));
        }
        // shortcut: slot tidak dipakai ulang; `MotionEvent` sendiri memakai pool.
        if let Dispose = call {
            return number(0);
        }
        let handle = long(0);
        let motion = *self.motion(handle)?;
        match call {
            Get(field) => number(motion.fields[field as usize] as u32 as u64),
            Set(field) => {
                self.motion(handle)?.fields[field as usize] = word(2) as i32;
                number(0)
            }
            GetTime(Time::Down) => number(motion.down_time),
            GetTime(Time::Event) => number(motion.event_time),
            SetDownTime => {
                self.motion(handle)?.down_time = long(2);
                number(0)
            }
            Offset => {
                let offset = &mut self.motion(handle)?.offset;
                offset.0 += f32::from_bits(word(2));
                offset.1 += f32::from_bits(word(3));
                number(0)
            }
            OffsetX => float(motion.offset.0),
            OffsetY => float(motion.offset.1),
            PointerCount => number(1),
            PointerId => number(motion.id as u32 as u64),
            FindPointer => {
                let found = if word(2) as i32 == motion.id {
                    0
                } else {
                    -1_i32
                };
                number(found as u32 as u64)
            }
            ToolType => number(motion.tool as u32 as u64),
            // `(ptr, axis, pointer, riwayat)`.
            Axis { raw } => {
                let (dx, dy) = if raw { (0.0, 0.0) } else { motion.offset };
                float(match word(2) {
                    0 => motion.x + dx,
                    1 => motion.y + dy,
                    2 => motion.pressure,
                    3 => motion.size,
                    VSCROLL => motion.scroll,
                    _ => 0.0,
                })
            }
            Coords => {
                let coords = object(4);
                let values = [
                    ("x", motion.x + motion.offset.0),
                    ("y", motion.y + motion.offset.1),
                    ("pressure", motion.pressure),
                    ("size", motion.size),
                ];
                for (name, value) in values {
                    let offset = self.boot_field(COORDS, name, "F")?;
                    self.vm()
                        .write_raw(coords, offset, b'F', value.to_bits().into());
                }
                number(0)
            }
            Properties => {
                let properties = object(3);
                for (name, value) in [("id", motion.id), ("toolType", motion.tool)] {
                    let offset = self.boot_field(PROPERTIES, name, "I")?;
                    self.vm()
                        .write_raw(properties, offset, b'I', value as u32 as u64);
                }
                number(0)
            }
            // `SOURCE_CLASS_POINTER`.
            Constant(value) => number(value.into()),
            // `SOURCE_MOUSE`: kursornya ada di pointer. Sumber lain tidak punya kursor.
            Cursor(axis) => float(match (motion.fields[Field::Source as usize], axis) {
                (0x2002, 0) => motion.x + motion.offset.0,
                (0x2002, _) => motion.y + motion.offset.1,
                _ => f32::NAN,
            }),
            IsTouch => {
                // `SOURCE_CLASS_POINTER`, dan `ACTION_DOWN` sampai `ACTION_POINTER_UP`: roda
                // dan hover bukan sentuhan.
                let pointer = motion.fields[Field::Source as usize] & 2 != 0;
                let touch = motion.fields[Field::Action as usize] & 0xFF <= 6;
                number((pointer && touch).into())
            }
            Initialize | Copy | Dispose => unreachable!("sudah ditangani di atas"),
        }
    }

    fn motion(&mut self, handle: u64) -> Exec<&mut Motion> {
        let at = (handle as usize).wrapping_sub(1);
        if at >= self.vm().machine.motions.len() {
            return self.verify_error("handle MotionEvent tidak dikenal");
        }
        Ok(&mut self.vm().machine.motions[at])
    }

    /// Menimpa `handle` kalau ada, seperti `MotionEvent` yang didaur ulang.
    fn store_motion(&mut self, handle: u64, motion: Motion) -> u64 {
        let motions = &mut self.vm().machine.motions;
        match motions.get_mut((handle as usize).wrapping_sub(1)) {
            Some(slot) => {
                *slot = motion;
                handle
            }
            None => {
                motions.push(motion);
                motions.len() as u64
            }
        }
    }

    /// Elemen pertama array objek.
    fn first(&mut self, array: ObjRef) -> Exec<ObjRef> {
        let element = self.vm().element(array, 0);
        let (offset, ty) = self.check(element)?;
        Ok(ObjRef(self.vm().read_raw(array, offset, ty) as u32))
    }

    /// Nilai `axis` di `PointerCoords` yang tidak punya field sendiri: bit dari kiri di
    /// `mPackedAxisBits`, nilainya urut menurut nomor axis.
    fn packed_axis(&mut self, coords: ObjRef, axis: u32) -> Exec<f32> {
        let bits = self.boot_field(COORDS, "mPackedAxisBits", "J")?;
        let values = self.boot_field(COORDS, "mPackedAxisValues", "[F")?;
        let bits = self.vm().read_raw(coords, bits, b'J');
        if bits & (1 << (63 - axis)) == 0 {
            return Ok(0.0);
        }
        let index = (bits >> (63 - axis)).count_ones() - 1;
        let values = ObjRef(self.vm().read_raw(coords, values, b'L') as u32);
        let element = self.vm().element(values, index as i32);
        let (offset, ty) = self.check(element)?;
        Ok(f32::from_bits(self.vm().read_raw(values, offset, ty) as u32))
    }

    fn int_field(&mut self, object: ObjRef, class: &str, name: &str) -> Exec<u32> {
        let offset = self.boot_field(class, name, "I")?;
        Ok(self.vm().read_raw(object, offset, b'I') as u32)
    }

    fn float_field(&mut self, coords: ObjRef, name: &str) -> Exec<f32> {
        let offset = self.boot_field(COORDS, name, "F")?;
        Ok(f32::from_bits(
            self.vm().read_raw(coords, offset, b'F') as u32
        ))
    }
}
