//! Tabel opcode Dalvik. Decoder, pemeriksaan method, dan disassembler membaca dari sini.

/// Susunan bit sebuah instruksi. Namanya sama dengan di spesifikasi DEX: jumlah code
/// unit, jumlah register, lalu jenis operand tambahan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    F10x,
    F12x,
    F11n,
    F11x,
    F10t,
    F20t,
    F22x,
    F21t,
    F21s,
    F21h,
    F21c,
    F23x,
    F22b,
    F22t,
    F22s,
    F22c,
    F32x,
    F30t,
    F31t,
    F31i,
    F31c,
    F35c,
    F3rc,
    F45cc,
    F4rcc,
    F51l,
}

impl Format {
    /// Panjang instruksi dalam code unit.
    pub const fn units(self) -> u32 {
        match self {
            Self::F10x | Self::F12x | Self::F11n | Self::F11x | Self::F10t => 1,
            Self::F20t
            | Self::F22x
            | Self::F21t
            | Self::F21s
            | Self::F21h
            | Self::F21c
            | Self::F23x
            | Self::F22b
            | Self::F22t
            | Self::F22s
            | Self::F22c => 2,
            Self::F32x
            | Self::F30t
            | Self::F31t
            | Self::F31i
            | Self::F31c
            | Self::F35c
            | Self::F3rc => 3,
            Self::F45cc | Self::F4rcc => 4,
            Self::F51l => 5,
        }
    }
}

/// Tabel yang dirujuk operand index sebuah instruksi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexKind {
    None,
    String,
    Type,
    Field,
    Method,
    MethodAndProto,
    CallSite,
    MethodHandle,
    Proto,
}

/// Ke mana eksekusi berlanjut kalau instruksi tidak melempar exception.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// Instruksi berikutnya.
    Next,
    /// Keluar dari method.
    Return,
    /// Selalu melempar exception.
    Throw,
    /// Selalu melompat.
    Goto,
    /// Melompat atau lanjut ke instruksi berikutnya.
    If,
    /// Salah satu target di payload, atau instruksi berikutnya.
    Switch,
}

/// Register yang memakai pasangan `vN` dan `vN+1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wide {
    pub a: bool,
    pub b: bool,
    pub c: bool,
}

const fn wide(a: bool, b: bool, c: bool) -> Wide {
    Wide { a, b, c }
}

const NONE: Wide = wide(false, false, false);
const A: Wide = wide(true, false, false);
const B: Wide = wide(false, true, false);
const AB: Wide = wide(true, true, false);
const BC: Wide = wide(false, true, true);
const ABC: Wide = wide(true, true, true);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpcodeInfo {
    pub mnemonic: &'static str,
    pub format: Format,
    pub index: IndexKind,
    pub wide: Wide,
    pub flow: Flow,
    /// Bisa melempar exception, jadi bisa berpindah ke handler.
    pub throws: bool,
}

macro_rules! opcodes {
    ($($byte:literal $name:ident $mnemonic:literal $format:ident $index:ident
        $wide:ident $flow:ident $throws:literal;)+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum Opcode {
            $($name = $byte,)+
        }

        impl Opcode {
            /// Semua opcode, terurut menurut nilainya.
            pub const ALL: &[Self] = &[$(Self::$name,)+];

            /// `None` untuk nilai yang tidak dipakai di DEX.
            pub const fn from_byte(byte: u8) -> Option<Self> {
                match byte {
                    $($byte => Some(Self::$name),)+
                    _ => None,
                }
            }

            pub const fn info(self) -> OpcodeInfo {
                match self {
                    $(Self::$name => OpcodeInfo {
                        mnemonic: $mnemonic,
                        format: Format::$format,
                        index: IndexKind::$index,
                        wide: $wide,
                        flow: Flow::$flow,
                        throws: $throws,
                    },)+
                }
            }
        }
    };
}

// Kolom: nilai, nama, mnemonic, format, index, register lebar, alur, bisa melempar.
opcodes! {
    0x00 Nop "nop" F10x None NONE Next false;
    0x01 Move "move" F12x None NONE Next false;
    0x02 MoveFrom16 "move/from16" F22x None NONE Next false;
    0x03 Move16 "move/16" F32x None NONE Next false;
    0x04 MoveWide "move-wide" F12x None AB Next false;
    0x05 MoveWideFrom16 "move-wide/from16" F22x None AB Next false;
    0x06 MoveWide16 "move-wide/16" F32x None AB Next false;
    0x07 MoveObject "move-object" F12x None NONE Next false;
    0x08 MoveObjectFrom16 "move-object/from16" F22x None NONE Next false;
    0x09 MoveObject16 "move-object/16" F32x None NONE Next false;
    0x0a MoveResult "move-result" F11x None NONE Next false;
    0x0b MoveResultWide "move-result-wide" F11x None A Next false;
    0x0c MoveResultObject "move-result-object" F11x None NONE Next false;
    0x0d MoveException "move-exception" F11x None NONE Next false;
    0x0e ReturnVoid "return-void" F10x None NONE Return false;
    0x0f Return "return" F11x None NONE Return false;
    0x10 ReturnWide "return-wide" F11x None A Return false;
    0x11 ReturnObject "return-object" F11x None NONE Return false;
    0x12 Const4 "const/4" F11n None NONE Next false;
    0x13 Const16 "const/16" F21s None NONE Next false;
    0x14 Const "const" F31i None NONE Next false;
    0x15 ConstHigh16 "const/high16" F21h None NONE Next false;
    0x16 ConstWide16 "const-wide/16" F21s None A Next false;
    0x17 ConstWide32 "const-wide/32" F31i None A Next false;
    0x18 ConstWide "const-wide" F51l None A Next false;
    0x19 ConstWideHigh16 "const-wide/high16" F21h None A Next false;
    0x1a ConstString "const-string" F21c String NONE Next true;
    0x1b ConstStringJumbo "const-string/jumbo" F31c String NONE Next true;
    0x1c ConstClass "const-class" F21c Type NONE Next true;
    0x1d MonitorEnter "monitor-enter" F11x None NONE Next true;
    0x1e MonitorExit "monitor-exit" F11x None NONE Next true;
    0x1f CheckCast "check-cast" F21c Type NONE Next true;
    0x20 InstanceOf "instance-of" F22c Type NONE Next true;
    0x21 ArrayLength "array-length" F12x None NONE Next true;
    0x22 NewInstance "new-instance" F21c Type NONE Next true;
    0x23 NewArray "new-array" F22c Type NONE Next true;
    0x24 FilledNewArray "filled-new-array" F35c Type NONE Next true;
    0x25 FilledNewArrayRange "filled-new-array/range" F3rc Type NONE Next true;
    0x26 FillArrayData "fill-array-data" F31t None NONE Next true;
    0x27 Throw "throw" F11x None NONE Throw true;
    0x28 Goto "goto" F10t None NONE Goto false;
    0x29 Goto16 "goto/16" F20t None NONE Goto false;
    0x2a Goto32 "goto/32" F30t None NONE Goto false;
    0x2b PackedSwitch "packed-switch" F31t None NONE Switch false;
    0x2c SparseSwitch "sparse-switch" F31t None NONE Switch false;
    0x2d CmplFloat "cmpl-float" F23x None NONE Next false;
    0x2e CmpgFloat "cmpg-float" F23x None NONE Next false;
    0x2f CmplDouble "cmpl-double" F23x None BC Next false;
    0x30 CmpgDouble "cmpg-double" F23x None BC Next false;
    0x31 CmpLong "cmp-long" F23x None BC Next false;
    0x32 IfEq "if-eq" F22t None NONE If false;
    0x33 IfNe "if-ne" F22t None NONE If false;
    0x34 IfLt "if-lt" F22t None NONE If false;
    0x35 IfGe "if-ge" F22t None NONE If false;
    0x36 IfGt "if-gt" F22t None NONE If false;
    0x37 IfLe "if-le" F22t None NONE If false;
    0x38 IfEqz "if-eqz" F21t None NONE If false;
    0x39 IfNez "if-nez" F21t None NONE If false;
    0x3a IfLtz "if-ltz" F21t None NONE If false;
    0x3b IfGez "if-gez" F21t None NONE If false;
    0x3c IfGtz "if-gtz" F21t None NONE If false;
    0x3d IfLez "if-lez" F21t None NONE If false;
    0x44 Aget "aget" F23x None NONE Next true;
    0x45 AgetWide "aget-wide" F23x None A Next true;
    0x46 AgetObject "aget-object" F23x None NONE Next true;
    0x47 AgetBoolean "aget-boolean" F23x None NONE Next true;
    0x48 AgetByte "aget-byte" F23x None NONE Next true;
    0x49 AgetChar "aget-char" F23x None NONE Next true;
    0x4a AgetShort "aget-short" F23x None NONE Next true;
    0x4b Aput "aput" F23x None NONE Next true;
    0x4c AputWide "aput-wide" F23x None A Next true;
    0x4d AputObject "aput-object" F23x None NONE Next true;
    0x4e AputBoolean "aput-boolean" F23x None NONE Next true;
    0x4f AputByte "aput-byte" F23x None NONE Next true;
    0x50 AputChar "aput-char" F23x None NONE Next true;
    0x51 AputShort "aput-short" F23x None NONE Next true;
    0x52 Iget "iget" F22c Field NONE Next true;
    0x53 IgetWide "iget-wide" F22c Field A Next true;
    0x54 IgetObject "iget-object" F22c Field NONE Next true;
    0x55 IgetBoolean "iget-boolean" F22c Field NONE Next true;
    0x56 IgetByte "iget-byte" F22c Field NONE Next true;
    0x57 IgetChar "iget-char" F22c Field NONE Next true;
    0x58 IgetShort "iget-short" F22c Field NONE Next true;
    0x59 Iput "iput" F22c Field NONE Next true;
    0x5a IputWide "iput-wide" F22c Field A Next true;
    0x5b IputObject "iput-object" F22c Field NONE Next true;
    0x5c IputBoolean "iput-boolean" F22c Field NONE Next true;
    0x5d IputByte "iput-byte" F22c Field NONE Next true;
    0x5e IputChar "iput-char" F22c Field NONE Next true;
    0x5f IputShort "iput-short" F22c Field NONE Next true;
    0x60 Sget "sget" F21c Field NONE Next true;
    0x61 SgetWide "sget-wide" F21c Field A Next true;
    0x62 SgetObject "sget-object" F21c Field NONE Next true;
    0x63 SgetBoolean "sget-boolean" F21c Field NONE Next true;
    0x64 SgetByte "sget-byte" F21c Field NONE Next true;
    0x65 SgetChar "sget-char" F21c Field NONE Next true;
    0x66 SgetShort "sget-short" F21c Field NONE Next true;
    0x67 Sput "sput" F21c Field NONE Next true;
    0x68 SputWide "sput-wide" F21c Field A Next true;
    0x69 SputObject "sput-object" F21c Field NONE Next true;
    0x6a SputBoolean "sput-boolean" F21c Field NONE Next true;
    0x6b SputByte "sput-byte" F21c Field NONE Next true;
    0x6c SputChar "sput-char" F21c Field NONE Next true;
    0x6d SputShort "sput-short" F21c Field NONE Next true;
    0x6e InvokeVirtual "invoke-virtual" F35c Method NONE Next true;
    0x6f InvokeSuper "invoke-super" F35c Method NONE Next true;
    0x70 InvokeDirect "invoke-direct" F35c Method NONE Next true;
    0x71 InvokeStatic "invoke-static" F35c Method NONE Next true;
    0x72 InvokeInterface "invoke-interface" F35c Method NONE Next true;
    0x74 InvokeVirtualRange "invoke-virtual/range" F3rc Method NONE Next true;
    0x75 InvokeSuperRange "invoke-super/range" F3rc Method NONE Next true;
    0x76 InvokeDirectRange "invoke-direct/range" F3rc Method NONE Next true;
    0x77 InvokeStaticRange "invoke-static/range" F3rc Method NONE Next true;
    0x78 InvokeInterfaceRange "invoke-interface/range" F3rc Method NONE Next true;
    0x7b NegInt "neg-int" F12x None NONE Next false;
    0x7c NotInt "not-int" F12x None NONE Next false;
    0x7d NegLong "neg-long" F12x None AB Next false;
    0x7e NotLong "not-long" F12x None AB Next false;
    0x7f NegFloat "neg-float" F12x None NONE Next false;
    0x80 NegDouble "neg-double" F12x None AB Next false;
    0x81 IntToLong "int-to-long" F12x None A Next false;
    0x82 IntToFloat "int-to-float" F12x None NONE Next false;
    0x83 IntToDouble "int-to-double" F12x None A Next false;
    0x84 LongToInt "long-to-int" F12x None B Next false;
    0x85 LongToFloat "long-to-float" F12x None B Next false;
    0x86 LongToDouble "long-to-double" F12x None AB Next false;
    0x87 FloatToInt "float-to-int" F12x None NONE Next false;
    0x88 FloatToLong "float-to-long" F12x None A Next false;
    0x89 FloatToDouble "float-to-double" F12x None A Next false;
    0x8a DoubleToInt "double-to-int" F12x None B Next false;
    0x8b DoubleToLong "double-to-long" F12x None AB Next false;
    0x8c DoubleToFloat "double-to-float" F12x None B Next false;
    0x8d IntToByte "int-to-byte" F12x None NONE Next false;
    0x8e IntToChar "int-to-char" F12x None NONE Next false;
    0x8f IntToShort "int-to-short" F12x None NONE Next false;
    0x90 AddInt "add-int" F23x None NONE Next false;
    0x91 SubInt "sub-int" F23x None NONE Next false;
    0x92 MulInt "mul-int" F23x None NONE Next false;
    0x93 DivInt "div-int" F23x None NONE Next true;
    0x94 RemInt "rem-int" F23x None NONE Next true;
    0x95 AndInt "and-int" F23x None NONE Next false;
    0x96 OrInt "or-int" F23x None NONE Next false;
    0x97 XorInt "xor-int" F23x None NONE Next false;
    0x98 ShlInt "shl-int" F23x None NONE Next false;
    0x99 ShrInt "shr-int" F23x None NONE Next false;
    0x9a UshrInt "ushr-int" F23x None NONE Next false;
    0x9b AddLong "add-long" F23x None ABC Next false;
    0x9c SubLong "sub-long" F23x None ABC Next false;
    0x9d MulLong "mul-long" F23x None ABC Next false;
    0x9e DivLong "div-long" F23x None ABC Next true;
    0x9f RemLong "rem-long" F23x None ABC Next true;
    0xa0 AndLong "and-long" F23x None ABC Next false;
    0xa1 OrLong "or-long" F23x None ABC Next false;
    0xa2 XorLong "xor-long" F23x None ABC Next false;
    0xa3 ShlLong "shl-long" F23x None AB Next false;
    0xa4 ShrLong "shr-long" F23x None AB Next false;
    0xa5 UshrLong "ushr-long" F23x None AB Next false;
    0xa6 AddFloat "add-float" F23x None NONE Next false;
    0xa7 SubFloat "sub-float" F23x None NONE Next false;
    0xa8 MulFloat "mul-float" F23x None NONE Next false;
    0xa9 DivFloat "div-float" F23x None NONE Next false;
    0xaa RemFloat "rem-float" F23x None NONE Next false;
    0xab AddDouble "add-double" F23x None ABC Next false;
    0xac SubDouble "sub-double" F23x None ABC Next false;
    0xad MulDouble "mul-double" F23x None ABC Next false;
    0xae DivDouble "div-double" F23x None ABC Next false;
    0xaf RemDouble "rem-double" F23x None ABC Next false;
    0xb0 AddInt2Addr "add-int/2addr" F12x None NONE Next false;
    0xb1 SubInt2Addr "sub-int/2addr" F12x None NONE Next false;
    0xb2 MulInt2Addr "mul-int/2addr" F12x None NONE Next false;
    0xb3 DivInt2Addr "div-int/2addr" F12x None NONE Next true;
    0xb4 RemInt2Addr "rem-int/2addr" F12x None NONE Next true;
    0xb5 AndInt2Addr "and-int/2addr" F12x None NONE Next false;
    0xb6 OrInt2Addr "or-int/2addr" F12x None NONE Next false;
    0xb7 XorInt2Addr "xor-int/2addr" F12x None NONE Next false;
    0xb8 ShlInt2Addr "shl-int/2addr" F12x None NONE Next false;
    0xb9 ShrInt2Addr "shr-int/2addr" F12x None NONE Next false;
    0xba UshrInt2Addr "ushr-int/2addr" F12x None NONE Next false;
    0xbb AddLong2Addr "add-long/2addr" F12x None AB Next false;
    0xbc SubLong2Addr "sub-long/2addr" F12x None AB Next false;
    0xbd MulLong2Addr "mul-long/2addr" F12x None AB Next false;
    0xbe DivLong2Addr "div-long/2addr" F12x None AB Next true;
    0xbf RemLong2Addr "rem-long/2addr" F12x None AB Next true;
    0xc0 AndLong2Addr "and-long/2addr" F12x None AB Next false;
    0xc1 OrLong2Addr "or-long/2addr" F12x None AB Next false;
    0xc2 XorLong2Addr "xor-long/2addr" F12x None AB Next false;
    0xc3 ShlLong2Addr "shl-long/2addr" F12x None A Next false;
    0xc4 ShrLong2Addr "shr-long/2addr" F12x None A Next false;
    0xc5 UshrLong2Addr "ushr-long/2addr" F12x None A Next false;
    0xc6 AddFloat2Addr "add-float/2addr" F12x None NONE Next false;
    0xc7 SubFloat2Addr "sub-float/2addr" F12x None NONE Next false;
    0xc8 MulFloat2Addr "mul-float/2addr" F12x None NONE Next false;
    0xc9 DivFloat2Addr "div-float/2addr" F12x None NONE Next false;
    0xca RemFloat2Addr "rem-float/2addr" F12x None NONE Next false;
    0xcb AddDouble2Addr "add-double/2addr" F12x None AB Next false;
    0xcc SubDouble2Addr "sub-double/2addr" F12x None AB Next false;
    0xcd MulDouble2Addr "mul-double/2addr" F12x None AB Next false;
    0xce DivDouble2Addr "div-double/2addr" F12x None AB Next false;
    0xcf RemDouble2Addr "rem-double/2addr" F12x None AB Next false;
    0xd0 AddIntLit16 "add-int/lit16" F22s None NONE Next false;
    0xd1 RsubInt "rsub-int" F22s None NONE Next false;
    0xd2 MulIntLit16 "mul-int/lit16" F22s None NONE Next false;
    0xd3 DivIntLit16 "div-int/lit16" F22s None NONE Next true;
    0xd4 RemIntLit16 "rem-int/lit16" F22s None NONE Next true;
    0xd5 AndIntLit16 "and-int/lit16" F22s None NONE Next false;
    0xd6 OrIntLit16 "or-int/lit16" F22s None NONE Next false;
    0xd7 XorIntLit16 "xor-int/lit16" F22s None NONE Next false;
    0xd8 AddIntLit8 "add-int/lit8" F22b None NONE Next false;
    0xd9 RsubIntLit8 "rsub-int/lit8" F22b None NONE Next false;
    0xda MulIntLit8 "mul-int/lit8" F22b None NONE Next false;
    0xdb DivIntLit8 "div-int/lit8" F22b None NONE Next true;
    0xdc RemIntLit8 "rem-int/lit8" F22b None NONE Next true;
    0xdd AndIntLit8 "and-int/lit8" F22b None NONE Next false;
    0xde OrIntLit8 "or-int/lit8" F22b None NONE Next false;
    0xdf XorIntLit8 "xor-int/lit8" F22b None NONE Next false;
    0xe0 ShlIntLit8 "shl-int/lit8" F22b None NONE Next false;
    0xe1 ShrIntLit8 "shr-int/lit8" F22b None NONE Next false;
    0xe2 UshrIntLit8 "ushr-int/lit8" F22b None NONE Next false;
    0xfa InvokePolymorphic "invoke-polymorphic" F45cc MethodAndProto NONE Next true;
    0xfb InvokePolymorphicRange "invoke-polymorphic/range" F4rcc MethodAndProto NONE Next true;
    0xfc InvokeCustom "invoke-custom" F35c CallSite NONE Next true;
    0xfd InvokeCustomRange "invoke-custom/range" F3rc CallSite NONE Next true;
    0xfe ConstMethodHandle "const-method-handle" F21c MethodHandle NONE Next true;
    0xff ConstMethodType "const-method-type" F21c Proto NONE Next true;
}
