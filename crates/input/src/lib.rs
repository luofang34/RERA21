#![forbid(unsafe_code)]
//! Platform- and HUD-independent input primitives for desktop, mobile, and Web.
//!
//! This crate intentionally has zero external dependencies and no dependency on
//! `winit`, `wasm-bindgen`, rendering, or game HUD chrome. Any RTS/strategy
//! client can share the same physical key mapping, pointer-lock policy,
//! continuous trackpad scroll accumulation, and canvas touch gesture router.

pub mod event;
pub mod key;
pub mod pointer;
pub mod touch;

pub use event::{HostInputEvent, InputSource, MouseButton};
pub use key::{Modifiers, PhysicalKey};
pub use pointer::{
    PointerLockInputs, PointerLockPolicy, ScrollAccumulator, ViewportRect, clamp_advance,
    pointer_lock_available, pointer_lock_eligible,
};
pub use touch::{CanvasTouch, TouchAction, TouchPhase, TouchZone};
