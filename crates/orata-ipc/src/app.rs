//! Skema pesan antara aplikasi dan broker. Pengirim tidak pernah ada di dalam
//! pesan aplikasi: broker mengenalinya dari sambungan.

use serde::{Deserialize, Serialize};

/// Isi `Request` dari aplikasi.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppRequest {
    /// Meneruskan `data` ke aplikasi lain. Dibalas `()`.
    Send { to: String, data: Vec<u8> },
}

/// Isi `Event` dari broker.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrokerEvent {
    /// `from` diisi broker, jadi bisa dipercaya. Kosong berarti broker sendiri.
    Message { from: String, data: Vec<u8> },
}
