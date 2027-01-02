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
}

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
}
