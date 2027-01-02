//! Native `MotionEvent` (P2-09, IN-2): satu pointer, dengan riwayat dan transformasi.
//!
//! shortcut: hanya satu pointer, jadi `nativeSplit` menyalin apa adanya. Multitouch di P4-06.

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
    AddBatch,
    HistorySize,
    Scale,
    /// Hanya posisi yang dilaporkan.
    #[cfg_attr(not(windows), allow(dead_code))]
    Transform,
    /// Posisi mentah ikut diubah.
    #[cfg_attr(not(windows), allow(dead_code))]
    ApplyTransform,
    Split,
    AxisName,
    AxisFromName,
    ReadParcel,
    WriteParcel,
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

/// Keadaan pointer pada satu waktu.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Sample {
    pub(super) time: u64,
    /// Posisi mentah.
    pub(super) x: f32,
    pub(super) y: f32,
    pressure: f32,
    size: f32,
    /// `AXIS_VSCROLL` dan `AXIS_HSCROLL`, dalam takik roda.
    vscroll: f32,
    hscroll: f32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Motion {
    fields: [i32; FIELDS],
    /// Dua baris pertama matriks 3x3 dari posisi mentah ke posisi yang dilaporkan.
    transform: [f32; 6],
    down_time: u64,
    id: i32,
    tool: i32,
    history: Vec<Sample>,
    current: Sample,
}

impl Motion {
    pub(super) fn action(&self) -> i32 {
        self.fields[Field::Action as usize] & 0xFF
    }

    /// Posisi yang dilaporkan untuk posisi mentah `(x, y)`.
    pub(super) fn place(&self, x: f32, y: f32) -> (f32, f32) {
        apply(&self.transform, x, y)
    }

    /// Semua sampel, yang terlama lebih dulu.
    pub(super) fn samples(&self) -> impl Iterator<Item = &Sample> {
        self.history.iter().chain([&self.current])
    }

    /// `position` dari Java: indeks riwayat, atau `HISTORY_CURRENT` yang negatif.
    fn sample(&self, position: u32) -> Sample {
        *self.history.get(position as usize).unwrap_or(&self.current)
    }
}

fn apply(m: &[f32; 6], x: f32, y: f32) -> (f32, f32) {
    (m[0] * x + m[1] * y + m[2], m[3] * x + m[4] * y + m[5])
}

/// `outer` sesudah `inner`.
fn concat(outer: &[f32; 6], inner: &[f32; 6]) -> [f32; 6] {
    let row = |r: &[f32]| {
        [
            r[0] * inner[0] + r[1] * inner[3],
            r[0] * inner[1] + r[1] * inner[4],
            r[0] * inner[2] + r[1] * inner[5] + r[2],
        ]
    };
    let ([a, b, c], [d, e, f]) = (row(&outer[..3]), row(&outer[3..]));
    [a, b, c, d, e, f]
}

const IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// `MotionEvent.AXIS_*` menurut nomornya; 29 sampai 31 tidak dipakai Android.
const AXES: [&str; 53] = [
    "X",
    "Y",
    "PRESSURE",
    "SIZE",
    "TOUCH_MAJOR",
    "TOUCH_MINOR",
    "TOOL_MAJOR",
    "TOOL_MINOR",
    "ORIENTATION",
    "VSCROLL",
    "HSCROLL",
    "Z",
    "RX",
    "RY",
    "RZ",
    "HAT_X",
    "HAT_Y",
    "LTRIGGER",
    "RTRIGGER",
    "THROTTLE",
    "RUDDER",
    "WHEEL",
    "GAS",
    "BRAKE",
    "DISTANCE",
    "TILT",
    "SCROLL",
    "RELATIVE_X",
    "RELATIVE_Y",
    "",
    "",
    "",
    "GENERIC_1",
    "GENERIC_2",
    "GENERIC_3",
    "GENERIC_4",
    "GENERIC_5",
    "GENERIC_6",
    "GENERIC_7",
    "GENERIC_8",
    "GENERIC_9",
    "GENERIC_10",
    "GENERIC_11",
    "GENERIC_12",
    "GENERIC_13",
    "GENERIC_14",
    "GENERIC_15",
    "GENERIC_16",
    "GESTURE_X_OFFSET",
    "GESTURE_Y_OFFSET",
    "GESTURE_SCROLL_X_DISTANCE",
    "GESTURE_SCROLL_Y_DISTANCE",
    "GESTURE_PINCH_SCALE_FACTOR",
];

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
    "nativeGetHistorySize:(J)I" => HistorySize,
    "nativeGetClassification:(J)I" => Constant(0),
    "nativeGetSurfaceRotation:(J)I" => Constant(0),
    "nativeGetId:(J)I" => Constant(0),
    "nativeAddBatch:(JJ[Landroid/view/MotionEvent$PointerCoords;I)V" => AddBatch,
    "nativeScale:(JF)V" => Scale,
    "nativeSplit:(JJI)J" => Split,
    "nativeAxisToString:(I)Ljava/lang/String;" => AxisName,
    "nativeAxisFromString:(Ljava/lang/String;)I" => AxisFromName,
    "nativeReadFromParcel:(JLandroid/os/Parcel;)J" => ReadParcel,
    "nativeWriteToParcel:(JLandroid/os/Parcel;)V" => WriteParcel,
};

/// `Matrix` hanya ada di Windows, tempat Skia di-build.
#[cfg(windows)]
pub(super) const MATRIX_NATIVES: &[(&str, MotionCall)] = motion! {
    "nativeTransform:(JLandroid/graphics/Matrix;)V" => Transform,
    "nativeApplyTransform:(JLandroid/graphics/Matrix;)V" => ApplyTransform,
};

const COORDS: &str = "Landroid/view/MotionEvent$PointerCoords;";
/// `MotionEvent.AXIS_VSCROLL` dan `AXIS_HSCROLL`.
const VSCROLL: u32 = 9;
const HSCROLL: u32 = 10;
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
            let coords = self.first(object(21))?;
            let mut motion = Motion {
                down_time: long(15),
                transform: IDENTITY,
                current: self.sample_of(coords, long(17))?,
                ..Motion::default()
            };
            motion.transform[2] = f32::from_bits(word(11));
            motion.transform[5] = f32::from_bits(word(12));
            let fields = [2, 3, 4, 5, 6, 7, 8, 9].map(|at| word(at) as i32);
            motion.fields[..fields.len()].copy_from_slice(&fields);
            let properties = self.first(object(20))?;
            motion.id = self.int_field(properties, PROPERTIES, "id")? as i32;
            motion.tool = self.int_field(properties, PROPERTIES, "toolType")? as i32;
            return number(self.store_motion(long(0), motion));
        }
        if let Copy = call {
            let source = self.motion(long(2))?.clone();
            return number(self.store_motion(long(0), source));
        }
        if let Split = call {
            let source = self.motion(long(2))?.clone();
            return number(self.store_motion(long(0), source));
        }
        // shortcut: slot tidak dipakai ulang; `MotionEvent` sendiri memakai pool.
        if let Dispose = call {
            return number(0);
        }
        match call {
            AxisName => {
                return match AXES.get(word(0) as usize).filter(|name| !name.is_empty()) {
                    Some(name) => {
                        let units: Vec<u16> = name.encode_utf16().collect();
                        self.string_result(&units)
                    }
                    None => number(0),
                };
            }
            AxisFromName => {
                let name = String::from_utf16_lossy(&self.units(object(0))?);
                let found = AXES.iter().position(|&axis| axis == name);
                return number(found.map_or(-1_i32 as u32, |at| at as u32).into());
            }
            ReadParcel => {
                let motion = self.read_motion(object(2))?;
                return number(self.store_motion(long(0), motion));
            }
            _ => {}
        }
        let handle = long(0);
        match call {
            Set(field) => {
                self.motion(handle)?.fields[field as usize] = word(2) as i32;
                return number(0);
            }
            SetDownTime => {
                self.motion(handle)?.down_time = long(2);
                return number(0);
            }
            Offset => {
                let transform = &mut self.motion(handle)?.transform;
                transform[2] += f32::from_bits(word(2));
                transform[5] += f32::from_bits(word(3));
                return number(0);
            }
            // `(ptr, waktu, coords[], meta)`.
            AddBatch => {
                let coords = self.first(object(4))?;
                let sample = self.sample_of(coords, long(2))?;
                let motion = self.motion(handle)?;
                let old = std::mem::replace(&mut motion.current, sample);
                motion.history.push(old);
                motion.fields[Field::Meta as usize] |= word(5) as i32;
                return number(0);
            }
            Scale => {
                let scale = f32::from_bits(word(2));
                let motion = self.motion(handle)?;
                motion.transform[2] *= scale;
                motion.transform[5] *= scale;
                for sample in motion.history.iter_mut().chain([&mut motion.current]) {
                    sample.x *= scale;
                    sample.y *= scale;
                    sample.size *= scale;
                }
                return number(0);
            }
            #[cfg(windows)]
            Transform | ApplyTransform => {
                let field = self.boot_field("Landroid/graphics/Matrix;", "native_instance", "J")?;
                let matrix = self.vm().read_raw(object(2), field, b'J');
                let matrix = self.matrix(matrix)?.0;
                let matrix = std::array::from_fn(|at| matrix[at]);
                let motion = self.motion(handle)?;
                if let Transform = call {
                    motion.transform = concat(&matrix, &motion.transform);
                } else {
                    for sample in motion.history.iter_mut().chain([&mut motion.current]) {
                        (sample.x, sample.y) = apply(&matrix, sample.x, sample.y);
                    }
                }
                return number(0);
            }
            WriteParcel => {
                let motion = self.motion(handle)?.clone();
                self.write_motion(object(2), &motion)?;
                return number(0);
            }
            _ => {}
        }
        // Yang tersisa hanya membaca.
        let motion = self.motion(handle)?;
        let value = match call {
            Get(field) => return number(motion.fields[field as usize] as u32 as u64),
            GetTime(Time::Down) => return number(motion.down_time),
            // `(ptr, posisi)`.
            GetTime(Time::Event) => return number(motion.sample(word(2)).time),
            HistorySize => return number(motion.history.len() as u64),
            OffsetX => motion.transform[2],
            OffsetY => motion.transform[5],
            PointerCount => return number(1),
            PointerId => return number(motion.id as u32 as u64),
            FindPointer => {
                let found = if word(2) as i32 == motion.id {
                    0
                } else {
                    -1_i32
                };
                return number(found as u32 as u64);
            }
            ToolType => return number(motion.tool as u32 as u64),
            // `(ptr, axis, pointer, posisi)`.
            Axis { raw } => {
                let sample = motion.sample(word(4));
                let (x, y) = if raw {
                    (sample.x, sample.y)
                } else {
                    motion.place(sample.x, sample.y)
                };
                match word(2) {
                    0 => x,
                    1 => y,
                    2 => sample.pressure,
                    3 => sample.size,
                    VSCROLL => sample.vscroll,
                    HSCROLL => sample.hscroll,
                    _ => 0.0,
                }
            }
            // `(ptr, pointer, posisi, coords)`.
            Coords => {
                let sample = motion.sample(word(3));
                let (x, y) = motion.place(sample.x, sample.y);
                let coords = object(4);
                let values = [
                    ("x", x),
                    ("y", y),
                    ("pressure", sample.pressure),
                    ("size", sample.size),
                ];
                for (name, value) in values {
                    let offset = self.boot_field(COORDS, name, "F")?;
                    self.vm()
                        .write_raw(coords, offset, b'F', value.to_bits().into());
                }
                return number(0);
            }
            Properties => {
                let values = [("id", motion.id), ("toolType", motion.tool)];
                for (name, value) in values {
                    let offset = self.boot_field(PROPERTIES, name, "I")?;
                    self.vm()
                        .write_raw(object(3), offset, b'I', value as u32 as u64);
                }
                return number(0);
            }
            Constant(value) => return number(value.into()),
            // `SOURCE_MOUSE`: kursornya ada di pointer. Sumber lain tidak punya kursor.
            Cursor(axis) => {
                let (x, y) = motion.place(motion.current.x, motion.current.y);
                match (motion.fields[Field::Source as usize], axis) {
                    (0x2002, 0) => x,
                    (0x2002, _) => y,
                    _ => f32::NAN,
                }
            }
            IsTouch => {
                // `SOURCE_CLASS_POINTER`, dan `ACTION_DOWN` sampai `ACTION_POINTER_UP`: roda
                // dan hover bukan sentuhan.
                let pointer = motion.fields[Field::Source as usize] & 2 != 0;
                let touch = motion.action() <= 6;
                return number((pointer && touch).into());
            }
            _ => unreachable!("sudah ditangani di atas"),
        };
        float(value)
    }

    pub(super) fn motion(&mut self, handle: u64) -> Exec<&mut Motion> {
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

    fn sample_of(&mut self, coords: ObjRef, time: u64) -> Exec<Sample> {
        Ok(Sample {
            time,
            x: self.float_field(coords, "x")?,
            y: self.float_field(coords, "y")?,
            pressure: self.float_field(coords, "pressure")?,
            size: self.float_field(coords, "size")?,
            vscroll: self.packed_axis(coords, VSCROLL)?,
            hscroll: self.packed_axis(coords, HSCROLL)?,
        })
    }

    fn write_motion(&mut self, parcel: ObjRef, motion: &Motion) -> Exec {
        let mut words: Vec<u32> = motion.fields.map(|field| field as u32).to_vec();
        words.extend([motion.id as u32, motion.tool as u32]);
        words.extend(motion.transform.map(f32::to_bits));
        let time = |value: u64| [value as u32, (value >> 32) as u32];
        words.extend(time(motion.down_time));
        words.push(motion.history.len() as u32 + 1);
        for sample in motion.samples() {
            words.extend(time(sample.time));
            let values = [
                sample.x,
                sample.y,
                sample.pressure,
                sample.size,
                sample.vscroll,
                sample.hscroll,
            ];
            words.extend(values.map(f32::to_bits));
        }
        self.parcel_write_words(parcel, &words)
    }

    fn read_motion(&mut self, parcel: ObjRef) -> Exec<Motion> {
        let head = self.parcel_read_words(parcel, FIELDS + 2 + 6 + 2 + 1)?;
        let time = |low: u32, high: u32| u64::from(low) | u64::from(high) << 32;
        let mut motion = Motion {
            fields: std::array::from_fn(|at| head[at] as i32),
            id: head[FIELDS] as i32,
            tool: head[FIELDS + 1] as i32,
            transform: std::array::from_fn(|at| f32::from_bits(head[FIELDS + 2 + at])),
            down_time: time(head[FIELDS + 8], head[FIELDS + 9]),
            ..Motion::default()
        };
        // Parcel bisa berisi apa saja; riwayat Android sendiri jauh di bawah ini.
        let count = head[FIELDS + 10].min(1024);
        for _ in 0..count {
            let words = self.parcel_read_words(parcel, 8)?;
            let value = |at: usize| f32::from_bits(words[at]);
            let sample = Sample {
                time: time(words[0], words[1]),
                x: value(2),
                y: value(3),
                pressure: value(4),
                size: value(5),
                vscroll: value(6),
                hscroll: value(7),
            };
            motion.history.push(sample);
        }
        motion.current = motion.history.pop().unwrap_or_default();
        Ok(motion)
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

#[cfg(test)]
mod tests {
    use super::{IDENTITY, apply, concat};

    #[test]
    fn transforms_compose_outer_after_inner() {
        let scale = [2.0, 0.0, 0.0, 0.0, 2.0, 0.0];
        let shift = [1.0, 0.0, 10.0, 0.0, 1.0, 20.0];
        assert_eq!(apply(&concat(&scale, &shift), 1.0, 1.0), (22.0, 42.0));
        assert_eq!(apply(&concat(&shift, &scale), 1.0, 1.0), (12.0, 22.0));
        assert_eq!(concat(&IDENTITY, &shift), shift);
    }
}
