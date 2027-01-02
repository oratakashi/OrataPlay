//! Skema pesan antara aplikasi dan broker. Pengirim tidak pernah ada di dalam
//! pesan aplikasi: broker mengenalinya dari sambungan.

use serde::{Deserialize, Serialize};

/// Isi `Request` dari aplikasi.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppRequest {
    /// Meneruskan `data` ke aplikasi lain. Dibalas `()`.
    Send { to: String, data: Vec<u8> },
    /// Membuka file dengan path Android virtual. Dibalas `u64`: nilai handle yang
    /// sudah diduplikasi ke proses peminta.
    Open { path: String, mode: OpenMode },
    /// Activity milik pengirim berpindah state. `component` seperti `a.b/.C`. Dibalas `()`.
    Activity {
        component: String,
        state: ActivityState,
    },
    /// Meminta window seukuran `width` x `height` piksel. Dibalas `u64`: handle section frame
    /// RGBA yang sudah diduplikasi ke proses peminta. Satu window per aplikasi.
    Window { width: u32, height: u32 },
    /// Menampilkan isi section frame saat ini. Dibalas `()`.
    Present,
    /// Bentuk kursor di atas window aplikasi, nomor `PointerIcon.TYPE_*`. Balasan: `()`.
    Cursor { kind: u32 },
    /// Kursor teks kolom yang diisi, dalam piksel frame. `ime` `false`: tidak ada kolom
    /// yang memakai IME. Balasan: `()`.
    TextInput {
        ime: bool,
        x: i32,
        y: i32,
        height: i32,
    },
    /// Aplikasi meminta keyboard layar ditampilkan atau disembunyikan. Balasan: `()`.
    SoftKeyboard { show: bool },
    /// Membaca clipboard Windows. Hanya dijawab selama window pengirim fokus. Dibalas
    /// `(u32, Option<String>)`: nomor urut clipboard, lalu teksnya kalau ada.
    ClipboardRead,
    /// Mengganti isi clipboard Windows, `None` berarti mengosongkan. Dibalas `u32`: nomor urut
    /// sesudahnya.
    ClipboardWrite { text: Option<String> },
}

/// Teks clipboard terbesar, dalam byte UTF-8. Muat di satu frame.
pub const CLIPBOARD_LIMIT: usize = 512 << 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActivityState {
    Resumed,
    Paused,
    Stopped,
    Destroyed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpenMode {
    /// File harus sudah ada.
    Read,
    /// Dibuat kalau belum ada, dikosongkan kalau sudah.
    Write,
    /// Dibuat kalau belum ada, isinya dipertahankan.
    ReadWrite,
}

/// Isi `Event` dari broker.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrokerEvent {
    /// `from` diisi broker, jadi bisa dipercaya. Kosong berarti broker sendiri.
    Message { from: String, data: Vec<u8> },
    /// Input di window aplikasi.
    Input(Input),
}

/// Satu kejadian input. Posisi dalam piksel frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Input {
    /// Mouse. `button` yang ditekan atau dilepas, `buttons` semua yang sedang ditekan
    /// (`MotionEvent.BUTTON_*`), `meta` milik `KeyEvent`.
    Pointer {
        action: PointerAction,
        x: i32,
        y: i32,
        button: i32,
        buttons: i32,
        meta: i32,
    },
    /// `code` dan `meta` memakai nilai `KeyEvent`.
    Key {
        down: bool,
        code: i32,
        meta: i32,
        /// Scan code perangkat keras.
        scan: u16,
        /// Tombol yang ditahan mengirim `down` lagi.
        repeat: bool,
        /// Huruf yang dihasilkan tombol ini menurut layout keyboard host. Tombol yang
        /// dikirim dengan hurufnya tidak disusul [`Input::Text`].
        typed: Option<char>,
    },
    /// Satu karakter yang diketik, sesuai layout keyboard host.
    Text(char),
    /// Roda mouse di posisi `x`, `y`; 120 satu takik, positif menjauhi pengguna atau ke kanan.
    Scroll {
        x: i32,
        y: i32,
        delta: i32,
        horizontal: bool,
        meta: i32,
    },
    /// Teks yang sedang disusun IME; kosong berarti dibatalkan.
    Compose(String),
    /// Teks jadi dari IME.
    Commit(String),
    /// Window mendapat atau kehilangan fokus keyboard.
    Focus(bool),
    /// Ukuran client area berubah, dalam piksel frame. Aplikasi lalu meminta window lagi
    /// dengan ukuran itu.
    Resize { width: u32, height: u32 },
}

/// Nilainya `MotionEvent.ACTION_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PointerAction {
    Down = 0,
    Up = 1,
    Move = 2,
    Cancel = 3,
    /// Bergerak tanpa tombol ditekan.
    Hover = 7,
    /// Keluar dari window.
    Leave = 10,
}
