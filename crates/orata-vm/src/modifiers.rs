//! Kombinasi access flag yang sah, mengikuti `dex_file_verifier.cc` di ART.

use orata_dex::access::{ABSTRACT, CONSTRUCTOR, NATIVE, PRIVATE, STATIC};

use crate::class::flags::{FINAL, INTERFACE, PROTECTED, PUBLIC};

const SYNCHRONIZED: u32 = 0x20;
const VOLATILE: u32 = 0x40;
const TRANSIENT: u32 = 0x80;
const VARARGS: u32 = 0x80;
const STRICT: u32 = 0x800;
const SYNTHETIC: u32 = 0x1000;
const ENUM: u32 = 0x4000;
const DECLARED_SYNCHRONIZED: u32 = 0x2_0000;
const JAVA_FLAGS: u32 = 0xffff;
const VISIBILITY: u32 = PUBLIC | PRIVATE | PROTECTED;

type Check = Result<(), &'static str>;

pub(crate) fn class(flags: u32) -> Check {
    let interface = flags & INTERFACE != 0;
    if interface && flags & ABSTRACT == 0 {
        Err("interface tidak abstract")
    } else if flags & ABSTRACT != 0 && flags & FINAL != 0 {
        Err("kelas abstract sekaligus final")
    } else {
        Ok(())
    }
}

pub(crate) fn field(flags: u32, in_interface: bool) -> Check {
    if flags & !JAVA_FLAGS != 0 {
        return Err("flag field tidak dikenal");
    }
    if (flags & VISIBILITY).count_ones() > 1 {
        return Err("lebih dari satu public, private, protected");
    }
    if in_interface {
        let required = PUBLIC | STATIC | FINAL;
        if flags & required != required {
            return Err("field interface harus public static final");
        }
        if flags & (PRIVATE | PROTECTED | VOLATILE | TRANSIENT | ENUM) != 0 {
            return Err("flag tidak boleh ada pada field interface");
        }
    } else if flags & (VOLATILE | FINAL) == VOLATILE | FINAL {
        return Err("field volatile sekaligus final");
    }
    Ok(())
}

/// Parser sudah menjamin static, direct atau virtual, nama konstruktor, dan ada atau
/// tidaknya kode. Yang tersisa diperiksa di sini. `proto` misalnya `(I)V`.
pub(crate) fn method(flags: u32, name: &[u8], proto: &[u8], in_interface: bool) -> Check {
    if flags & !(JAVA_FLAGS | CONSTRUCTOR | DECLARED_SYNCHRONIZED) != 0 {
        return Err("flag method tidak dikenal");
    }
    if (flags & VISIBILITY).count_ones() > 1 {
        return Err("lebih dari satu public, private, protected");
    }
    let is_init = name == b"<init>";
    let constructor = is_init || name == b"<clinit>";
    if name == b"<clinit>" && proto != b"()V" {
        return Err("<clinit> harus ()V");
    }
    if is_init && !proto.ends_with(b")V") {
        return Err("konstruktor harus void");
    }
    if in_interface && flags & (PUBLIC | STATIC | PRIVATE) == 0 {
        return Err("method interface harus public atau private");
    }
    if flags & (NATIVE | ABSTRACT) != 0 {
        if constructor {
            return Err("konstruktor harus punya kode");
        }
        let forbidden = PRIVATE | STATIC | FINAL | NATIVE | STRICT | SYNCHRONIZED;
        if flags & ABSTRACT != 0 && flags & forbidden != 0 {
            return Err("flag tidak boleh ada pada method abstract");
        }
        if in_interface && flags & (PUBLIC | ABSTRACT) != PUBLIC | ABSTRACT {
            return Err("method interface tanpa kode harus public abstract");
        }
        return Ok(());
    }
    let allowed = PUBLIC | PRIVATE | PROTECTED | STRICT | VARARGS | SYNTHETIC;
    if is_init && flags & JAVA_FLAGS & !allowed != 0 {
        return Err("flag tidak boleh ada pada konstruktor");
    }
    Ok(())
}
