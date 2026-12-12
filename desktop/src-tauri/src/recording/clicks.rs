//! **The clicks while you record** (12 Dec 2026, from Claude's own notes on
//! the maintainer's recordings: "shows when the user pressed a button rather
//! than just hovered over it"): the person's own mouse presses — left,
//! right, middle — with when and where, heard by the keyboard hook's mouse
//! hook (`input_hook`, as computer use's take-over is). Only while a
//! recording runs; never a key, never what's typed.
//!
//! The capture looks at the screen just after each (`capture.rs`), the keeper
//! keeps that frame with a ring where the click was even if nothing changed
//! (`frames.rs`), and the recording lists them on the frames' clock.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;

static ON: AtomicBool = AtomicBool::new(false);
/// The clicks since the recording started: when, which button, where on the
/// virtual desktop.
static CLICKS: Mutex<Vec<(Instant, &'static str, i32, i32)>> = Mutex::new(Vec::new());

/// The mouse buttons' presses this listens for (`WM_*BUTTONDOWN`). Pure.
pub fn button_of(msg: u32) -> Option<&'static str> {
    match msg {
        0x0201 => Some("left"),
        0x0204 => Some("right"),
        0x0207 => Some("middle"),
        _ => None,
    }
}

/// **The person's own mouse** (the hook, not injected): a press while a
/// recording runs is noted. Cheap: an atomic first.
pub fn person_mouse(msg: u32, x: i32, y: i32) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    if let Some(button) = button_of(msg) {
        CLICKS.lock().unwrap_or_else(|p| p.into_inner()).push((Instant::now(), button, x, y));
    }
}

/// A recording starts listening for clicks (the old ones forgotten).
pub fn begin() {
    CLICKS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    ON.store(true, Ordering::SeqCst);
}

/// The recording stopped: every click it heard.
pub fn end() -> Vec<(Instant, &'static str, i32, i32)> {
    ON.store(false, Ordering::SeqCst);
    std::mem::take(&mut *CLICKS.lock().unwrap_or_else(|p| p.into_inner()))
}

/// The latest click (when, where).
pub fn latest() -> Option<(Instant, i32, i32)> {
    CLICKS.lock().unwrap_or_else(|p| p.into_inner()).last().map(|c| (c.0, c.2, c.3))
}

/// Test mode: a click "heard" now, at `(x, y)` on the virtual desktop.
#[cfg(debug_assertions)]
pub fn stage(x: i32, y: i32) {
    if ON.load(Ordering::Relaxed) {
        CLICKS.lock().unwrap_or_else(|p| p.into_inner()).push((Instant::now(), "left", x, y));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_three_buttons_presses_count() {
        assert_eq!(button_of(0x0201), Some("left"));
        assert_eq!(button_of(0x0204), Some("right"));
        assert_eq!(button_of(0x0207), Some("middle"));
        // Their releases, a move, the wheel: none.
        for msg in [0x0202, 0x0205, 0x0200, 0x020A] {
            assert_eq!(button_of(msg), None);
        }
    }
}
