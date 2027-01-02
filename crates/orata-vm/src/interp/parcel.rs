//! `android.os.Parcel` (P2-05): buffer byte dengan tata letak yang sama seperti Android.
//! Semua tulisan rata 4 byte. Binder dan file descriptor disimpan sebagai referensi objek
//! di posisinya, dan menjadi root GC.

use std::collections::BTreeMap;

use super::Exec;
use super::thread::Cx;
use crate::heap::ObjRef;
use crate::vm::VmError;

/// Byte yang ditempati satu objek, sebesar `flat_binder_object`.
const OBJECT: usize = 24;
/// `'SYST'`, penanda di depan nama interface.
const HEADER: i32 = 0x5359_5354;

#[derive(Default)]
pub(crate) struct Parcel {
    data: Vec<u8>,
    position: usize,
    capacity: usize,
    objects: BTreeMap<usize, ObjRef>,
}

fn padded(length: usize) -> usize {
    length.div_ceil(4) * 4
}

impl Parcel {
    pub(super) fn objects(&self) -> impl Iterator<Item = ObjRef> + '_ {
        self.objects.values().copied()
    }

    /// Menimpa mulai posisi sekarang, rata 4 byte. Objek yang tertimpa hilang.
    fn write(&mut self, bytes: &[u8]) {
        let (start, end) = (self.position, self.position + padded(bytes.len()));
        if self.data.len() < end {
            self.data.resize(end, 0);
        }
        self.data[start..end].fill(0);
        self.data[start..start + bytes.len()].copy_from_slice(bytes);
        self.objects
            .retain(|&at, _| at + OBJECT <= start || at >= end);
        self.position = end;
    }

    /// `length` byte berikutnya. `None` kalau melewati akhir; posisinya tetap.
    fn read(&mut self, length: usize) -> Option<&[u8]> {
        let start = self.position;
        let end = start.checked_add(padded(length))?;
        if end > self.data.len() {
            return None;
        }
        self.position = end;
        Some(&self.data[start..start + length])
    }

    pub(super) fn write_i32(&mut self, value: i32) {
        self.write(&value.to_le_bytes());
    }

    /// Seperti Android: membaca melewati akhir menghasilkan 0.
    pub(super) fn read_i32(&mut self) -> i32 {
        self.read(4)
            .and_then(|bytes| bytes.try_into().ok())
            .map_or(0, i32::from_le_bytes)
    }

    fn read_i64(&mut self) -> i64 {
        self.read(8)
            .and_then(|bytes| bytes.try_into().ok())
            .map_or(0, i64::from_le_bytes)
    }

    /// Panjang lalu isi; `None` menjadi panjang -1.
    fn write_array(&mut self, bytes: Option<&[u8]>) {
        match bytes {
            None => self.write_i32(-1),
            Some(bytes) => {
                self.write_i32(bytes.len() as i32);
                self.write(bytes);
            }
        }
    }

    fn read_array(&mut self) -> Option<Vec<u8>> {
        let length = usize::try_from(self.read_i32()).ok()?;
        self.read(length).map(<[u8]>::to_vec)
    }

    /// `String16`: jumlah karakter, UTF-16, lalu nol.
    fn write_string16(&mut self, units: Option<&[u16]>) {
        let Some(units) = units else {
            return self.write_i32(-1);
        };
        self.write_i32(units.len() as i32);
        let bytes: Vec<u8> = units
            .iter()
            .chain([&0])
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        self.write(&bytes);
    }

    fn read_string16(&mut self) -> Option<Vec<u16>> {
        let length = usize::try_from(self.read_i32()).ok()?;
        let bytes = self.read(length.checked_add(1)?.checked_mul(2)?)?;
        let units = bytes[..length * 2].as_chunks::<2>().0;
        Some(units.iter().map(|&pair| u16::from_le_bytes(pair)).collect())
    }

    /// `String8`: jumlah byte, UTF-8, lalu nol.
    fn write_string8(&mut self, text: Option<&str>) {
        let Some(text) = text else {
            return self.write_i32(-1);
        };
        self.write_i32(text.len() as i32);
        let mut bytes = text.as_bytes().to_vec();
        bytes.push(0);
        self.write(&bytes);
    }

    fn read_string8(&mut self) -> Option<String> {
        let length = usize::try_from(self.read_i32()).ok()?;
        let bytes = self.read(length.checked_add(1)?)?;
        Some(String::from_utf8_lossy(&bytes[..length]).into_owned())
    }

    fn write_object(&mut self, object: ObjRef) {
        let at = self.position;
        self.write(&[0; OBJECT]);
        if !object.is_null() {
            self.objects.insert(at, object);
        }
    }

    fn read_object(&mut self) -> ObjRef {
        let at = self.position;
        match self.read(OBJECT) {
            Some(_) => self.objects.get(&at).copied().unwrap_or(ObjRef::NULL),
            None => ObjRef::NULL,
        }
    }

    fn set_size(&mut self, size: usize) {
        self.data.resize(size, 0);
        self.objects.retain(|&at, _| at + OBJECT <= size);
        self.position = self.position.min(size);
    }

    fn range(&self, offset: i32, length: i32) -> Option<std::ops::Range<usize>> {
        let start = usize::try_from(offset).ok()?;
        let end = start.checked_add(usize::try_from(length).ok()?)?;
        (end <= self.data.len()).then_some(start..end)
    }

    /// Menyalin `range` milik `source` ke posisi sekarang, beserta objeknya.
    fn append(&mut self, source: &Parcel, range: std::ops::Range<usize>) {
        let base = self.position;
        self.write(&source.data[range.clone()]);
        for (&at, &object) in source.objects.range(range.clone()) {
            if at + OBJECT <= range.end {
                self.objects.insert(base + at - range.start, object);
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Call {
    Create,
    Destroy,
    FreeBuffer,
    DataSize,
    DataAvail,
    DataPosition,
    DataCapacity,
    SetDataSize,
    SetDataPosition,
    SetDataCapacity,
    WriteInt,
    WriteLong,
    ReadInt,
    ReadLong,
    WriteByteArray,
    CreateByteArray,
    ReadByteArray,
    WriteString16,
    ReadString16,
    WriteString8,
    ReadString8,
    WriteObject,
    ReadObject,
    Marshall,
    Unmarshall,
    AppendFrom,
    CompareData,
    CompareRange,
    HasObjects,
    HasObjectsInRange,
    WriteToken,
    EnforceToken,
    True,
    Zero,
    WorkSource,
}

macro_rules! natives {
    ($(($name:literal, $call:ident)),* $(,)?) => {
        &[$((concat!("Landroid/os/Parcel;.", $name), Call::$call)),*]
    };
}

pub(super) const NATIVES: &[(&str, Call)] = natives![
    ("nativeCreate:()J", Create),
    ("nativeDestroy:(J)V", Destroy),
    ("nativeFreeBuffer:(J)V", FreeBuffer),
    ("nativeDataSize:(J)I", DataSize),
    ("nativeDataAvail:(J)I", DataAvail),
    ("nativeDataPosition:(J)I", DataPosition),
    ("nativeDataCapacity:(J)I", DataCapacity),
    ("nativeSetDataSize:(JI)V", SetDataSize),
    ("nativeSetDataPosition:(JI)V", SetDataPosition),
    ("nativeSetDataCapacity:(JI)V", SetDataCapacity),
    // `float` dan `double` sama bitnya dengan `int` dan `long`.
    ("nativeWriteInt:(JI)I", WriteInt),
    ("nativeWriteFloat:(JF)I", WriteInt),
    ("nativeWriteLong:(JJ)I", WriteLong),
    ("nativeWriteDouble:(JD)I", WriteLong),
    ("nativeReadInt:(J)I", ReadInt),
    ("nativeReadFloat:(J)F", ReadInt),
    ("nativeReadLong:(J)J", ReadLong),
    ("nativeReadDouble:(J)D", ReadLong),
    ("nativeWriteByteArray:(J[BII)V", WriteByteArray),
    // shortcut: blob besar tetap disalin ke dalam buffer, bukan lewat ashmem.
    ("nativeWriteBlob:(J[BII)V", WriteByteArray),
    ("nativeCreateByteArray:(J)[B", CreateByteArray),
    ("nativeReadBlob:(J)[B", CreateByteArray),
    ("nativeReadByteArray:(J[BI)Z", ReadByteArray),
    ("nativeWriteString16:(JLjava/lang/String;)V", WriteString16),
    ("nativeReadString16:(J)Ljava/lang/String;", ReadString16),
    ("nativeWriteString8:(JLjava/lang/String;)V", WriteString8),
    ("nativeReadString8:(J)Ljava/lang/String;", ReadString8),
    (
        "nativeWriteStrongBinder:(JLandroid/os/IBinder;)V",
        WriteObject
    ),
    ("nativeReadStrongBinder:(J)Landroid/os/IBinder;", ReadObject),
    (
        "nativeWriteFileDescriptor:(JLjava/io/FileDescriptor;)V",
        WriteObject
    ),
    (
        "nativeReadFileDescriptor:(J)Ljava/io/FileDescriptor;",
        ReadObject
    ),
    ("nativeMarshall:(J)[B", Marshall),
    ("nativeUnmarshall:(J[BII)V", Unmarshall),
    ("nativeAppendFrom:(JJII)V", AppendFrom),
    ("nativeCompareData:(JJ)I", CompareData),
    ("nativeCompareDataInRange:(JIJII)Z", CompareRange),
    // shortcut: binder dan file descriptor tidak dibedakan.
    ("nativeHasBinders:(J)Z", HasObjects),
    ("nativeHasFileDescriptors:(J)Z", HasObjects),
    ("nativeHasBindersInRange:(JII)Z", HasObjectsInRange),
    ("nativeHasFileDescriptorsInRange:(JII)Z", HasObjectsInRange),
    (
        "nativeWriteInterfaceToken:(JLjava/lang/String;)V",
        WriteToken
    ),
    (
        "nativeEnforceInterface:(JLjava/lang/String;)V",
        EnforceToken
    ),
    ("nativePushAllowFds:(JZ)Z", True),
    ("nativeRestoreAllowFds:(JZ)V", Zero),
    ("nativeMarkForBinder:(JLandroid/os/IBinder;)V", Zero),
    ("nativeMarkSensitive:(J)V", Zero),
    ("nativeIsForRpc:(J)Z", Zero),
    ("nativeGetOpenAshmemSize:(J)J", Zero),
    ("nativeReadCallingWorkSourceUid:(J)I", WorkSource),
    ("nativeReplaceCallingWorkSourceUid:(JI)Z", Zero),
];

impl Cx<'_, '_, '_, '_> {
    pub(super) fn parcel_native(
        &mut self,
        call: Call,
        arguments: &[(u32, ObjRef)],
    ) -> Exec<(u64, ObjRef)> {
        let word = |at: usize| arguments.get(at).map_or(0, |a| a.0);
        let long = |at: usize| u64::from(word(at)) | u64::from(word(at + 1)) << 32;
        let object = |at: usize| arguments.get(at).map_or(ObjRef::NULL, |a| a.1);
        let number = |value: u64| Ok((value, ObjRef::NULL));
        if matches!(call, Call::Create) {
            let parcels = &mut self.vm().machine.parcels;
            let slot = parcels.iter().position(Option::is_none);
            let slot = slot.unwrap_or_else(|| {
                parcels.push(None);
                parcels.len() - 1
            });
            parcels[slot] = Some(Parcel::default());
            return number(slot as u64 + 1);
        }
        if matches!(call, Call::True) {
            return number(1);
        }
        if matches!(call, Call::Zero) {
            return number(0);
        }
        if matches!(call, Call::WorkSource) {
            return number(u64::from(u32::MAX));
        }
        let handle = long(0) as usize;
        match call {
            Call::Destroy => {
                let slot = handle.checked_sub(1);
                if let Some(slot) = slot.and_then(|at| self.vm().machine.parcels.get_mut(at)) {
                    *slot = None;
                }
                number(0)
            }
            Call::FreeBuffer => {
                *self.parcel(handle)? = Parcel::default();
                number(0)
            }
            Call::DataSize => number(self.parcel(handle)?.data.len() as u64),
            Call::DataAvail => {
                let parcel = self.parcel(handle)?;
                number(parcel.data.len().saturating_sub(parcel.position) as u64)
            }
            Call::DataPosition => number(self.parcel(handle)?.position as u64),
            Call::DataCapacity => {
                let parcel = self.parcel(handle)?;
                number(parcel.capacity.max(parcel.data.len()) as u64)
            }
            Call::SetDataSize => {
                let size = self.length(word(2))?;
                self.parcel(handle)?.set_size(size);
                number(0)
            }
            Call::SetDataPosition => {
                let position = self.length(word(2))?;
                self.parcel(handle)?.position = position;
                number(0)
            }
            Call::SetDataCapacity => {
                let capacity = self.length(word(2))?;
                self.parcel(handle)?.capacity = capacity;
                number(0)
            }
            Call::WriteInt => {
                self.parcel(handle)?.write_i32(word(2) as i32);
                number(0)
            }
            Call::WriteLong => {
                self.parcel(handle)?.write(&long(2).to_le_bytes());
                number(0)
            }
            Call::ReadInt => number(self.parcel(handle)?.read_i32() as u32 as u64),
            Call::ReadLong => number(self.parcel(handle)?.read_i64() as u64),
            Call::WriteByteArray => {
                let bytes = match object(2) {
                    array if array.is_null() => None,
                    array => Some(self.byte_range(array, word(3) as i32, word(4) as i32)?),
                };
                self.parcel(handle)?.write_array(bytes.as_deref());
                number(0)
            }
            Call::CreateByteArray => match self.parcel(handle)?.read_array() {
                Some(bytes) => self.new_bytes(&bytes),
                None => number(0),
            },
            Call::ReadByteArray => {
                let bytes = self.parcel(handle)?.read_array();
                let wanted = word(3) as usize;
                let Some(bytes) = bytes.filter(|bytes| bytes.len() == wanted) else {
                    return number(0);
                };
                self.byte_range(object(2), 0, wanted as i32)?;
                for (index, byte) in (0..).zip(bytes) {
                    let slot = self.vm().element(object(2), index);
                    let (at, ty) = self.check(slot)?;
                    self.vm().write_raw(object(2), at, ty, byte.into());
                }
                number(1)
            }
            Call::WriteString16 => {
                let units = self.optional_units(object(2))?;
                self.parcel(handle)?.write_string16(units.as_deref());
                number(0)
            }
            Call::ReadString16 => match self.parcel(handle)?.read_string16() {
                Some(units) => self.string_result(&units),
                None => number(0),
            },
            Call::WriteString8 => {
                let units = self.optional_units(object(2))?;
                let text = units.map(|units| String::from_utf16_lossy(&units));
                self.parcel(handle)?.write_string8(text.as_deref());
                number(0)
            }
            Call::ReadString8 => match self.parcel(handle)?.read_string8() {
                Some(text) => self.string_result(&text.encode_utf16().collect::<Vec<_>>()),
                None => number(0),
            },
            Call::WriteObject => {
                let value = object(2);
                self.parcel(handle)?.write_object(value);
                number(0)
            }
            Call::ReadObject => {
                let value = self.parcel(handle)?.read_object();
                Ok((value.0.into(), value))
            }
            Call::Marshall => {
                let parcel = self.parcel(handle)?;
                if !parcel.objects.is_empty() {
                    let message = "Tried to marshall a Parcel that contains objects";
                    return Err(
                        self.throw("Ljava/lang/RuntimeException;", Some(message.to_owned()))
                    );
                }
                let bytes = parcel.data.clone();
                self.new_bytes(&bytes)
            }
            Call::Unmarshall => {
                let bytes = self.byte_range(object(2), word(3) as i32, word(4) as i32)?;
                let parcel = self.parcel(handle)?;
                *parcel = Parcel::default();
                parcel.write(&bytes);
                number(0)
            }
            Call::AppendFrom => {
                // Argumen: tujuan, sumber, offset, panjang.
                let source = self.parcel(long(2) as usize)?;
                let Some(range) = source.range(word(4) as i32, word(5) as i32) else {
                    return Err(self.throw("Ljava/lang/IllegalArgumentException;", None));
                };
                let mut copy = Parcel::default();
                copy.append(source, range);
                let length = copy.data.len();
                self.parcel(handle)?.append(&copy, 0..length);
                number(0)
            }
            Call::CompareData => {
                let other = self.parcel(long(2) as usize)?.data.clone();
                let order = self.parcel(handle)?.data.cmp(&other);
                number(u64::from(order as i32 as u32))
            }
            // Argumen: parcel, offset, parcel lain, offset lain, panjang.
            Call::CompareRange => {
                let (other, from, length) = (long(3) as usize, word(5) as i32, word(6) as i32);
                let other = self.parcel(other)?;
                let theirs = other.range(from, length).map(|r| other.data[r].to_vec());
                let mine = self.parcel(handle)?;
                let mine = mine.range(word(2) as i32, length).map(|r| &mine.data[r]);
                number((mine.is_some() && mine == theirs.as_deref()).into())
            }
            Call::HasObjects => number((!self.parcel(handle)?.objects.is_empty()).into()),
            Call::HasObjectsInRange => {
                let parcel = self.parcel(handle)?;
                let range = parcel.range(word(2) as i32, word(3) as i32);
                let found = range.is_some_and(|range| parcel.objects.range(range).next().is_some());
                number(found.into())
            }
            Call::WriteToken => {
                let units = self.optional_units(object(2))?;
                let parcel = self.parcel(handle)?;
                // Kebijakan `StrictMode`, work source, lalu penanda.
                for value in [0, -1, HEADER] {
                    parcel.write_i32(value);
                }
                parcel.write_string16(units.as_deref());
                number(0)
            }
            Call::EnforceToken => {
                let wanted = self.optional_units(object(2))?;
                let parcel = self.parcel(handle)?;
                let header = [parcel.read_i32(), parcel.read_i32(), parcel.read_i32()];
                if header[2] != HEADER || parcel.read_string16() != wanted {
                    let message = "Binder invocation to an incorrect interface";
                    return Err(
                        self.throw("Ljava/lang/SecurityException;", Some(message.to_owned()))
                    );
                }
                number(0)
            }
            Call::Create | Call::True | Call::Zero | Call::WorkSource => number(0),
        }
    }

    /// Menulis `words` ke objek `android.os.Parcel`, untuk native lain.
    pub(super) fn parcel_write_words(&mut self, parcel: ObjRef, words: &[u32]) -> Exec {
        let handle = self.parcel_handle(parcel)?;
        let parcel = self.parcel(handle)?;
        for &word in words {
            parcel.write_i32(word as i32);
        }
        Ok(())
    }

    pub(super) fn parcel_read_words(&mut self, parcel: ObjRef, count: usize) -> Exec<Vec<u32>> {
        let handle = self.parcel_handle(parcel)?;
        let parcel = self.parcel(handle)?;
        Ok((0..count).map(|_| parcel.read_i32() as u32).collect())
    }

    fn parcel_handle(&mut self, parcel: ObjRef) -> Exec<usize> {
        let field = self.boot_field("Landroid/os/Parcel;", "mNativePtr", "J")?;
        Ok(self.vm().read_raw(parcel, field, b'J') as usize)
    }

    pub(super) fn parcel(&mut self, handle: usize) -> Exec<&mut Parcel> {
        let found = handle.checked_sub(1).filter(|&at| {
            self.vm()
                .machine
                .parcels
                .get(at)
                .is_some_and(Option::is_some)
        });
        let Some(at) = found else {
            return Err(self.raise(VmError::NullPointer));
        };
        match &mut self.vm().machine.parcels[at] {
            Some(parcel) => Ok(parcel),
            None => unreachable!("sudah diperiksa"),
        }
    }

    /// Ukuran atau posisi dari aplikasi: tidak negatif dan muat di heap.
    fn length(&mut self, value: u32) -> Exec<usize> {
        let limit = self.vm().heap_limit();
        match usize::try_from(value as i32).ok().filter(|&v| v <= limit) {
            Some(value) => Ok(value),
            None => Err(self.raise(VmError::OutOfMemory)),
        }
    }

    fn optional_units(&mut self, string: ObjRef) -> Exec<Option<Vec<u16>>> {
        if string.is_null() {
            return Ok(None);
        }
        self.units(string).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_are_padded_and_round_trip() {
        let mut parcel = Parcel::default();
        let units: Vec<u16> = "halo".encode_utf16().collect();
        parcel.write_string16(Some(&units));
        assert_eq!(parcel.data.len(), 4 + 12);
        parcel.write_string8(Some("é"));
        parcel.write_string16(None);
        parcel.position = 0;
        assert_eq!(parcel.read_string16(), Some(units));
        assert_eq!(parcel.read_string8(), Some("é".to_owned()));
        assert_eq!(parcel.read_string16(), None);
        assert_eq!(parcel.read_i32(), 0);
    }

    #[test]
    fn hostile_lengths_do_not_panic() {
        for length in [i32::MAX, i32::MIN, 1000] {
            let mut parcel = Parcel::default();
            parcel.write_i32(length);
            parcel.position = 0;
            assert_eq!(parcel.read_string16(), None);
            parcel.position = 0;
            assert_eq!(parcel.read_array(), None);
        }
    }

    #[test]
    fn overwriting_or_truncating_drops_objects() {
        let mut parcel = Parcel::default();
        parcel.write_object(ObjRef(8));
        parcel.write_object(ObjRef(16));
        parcel.position = 0;
        parcel.write_i32(1);
        assert_eq!(parcel.objects().collect::<Vec<_>>(), [ObjRef(16)]);
        parcel.set_size(OBJECT);
        assert_eq!(parcel.objects().next(), None);
    }
}
