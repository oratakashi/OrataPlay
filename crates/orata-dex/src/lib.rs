//! Parser dan validator DEX, tanpa akses OS.
//!
//! Semua input dianggap tidak tepercaya: file rusak harus menghasilkan error
//! bertipe, bukan panic. Lint di bawah menegakkan aturan itu di luar tes.

#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(
        clippy::arithmetic_side_effects,
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic,
        clippy::unwrap_used
    )
)]
