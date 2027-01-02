//! Window Win32 dan memori frame bersama (docs/adr/0015-window-dan-frame.md).
//!
//! Broker membuat [`Frame`] dan [`Window`]. Aplikasi hanya membuka [`Frame`] dari handle yang
//! diduplikasi broker, lalu menulis pikselnya.

#![cfg(windows)]

pub mod clipboard;
mod frame;
#[cfg(windows)]
mod ime;
mod keys;
mod window;

pub use frame::{Frame, MAX_SIDE};
pub use window::Window;
