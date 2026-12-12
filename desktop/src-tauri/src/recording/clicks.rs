//! **The clicks while you record** (12 Dec 2026, from Claude's own notes on
//! the maintainer's recordings: "shows when the user pressed a button rather
//! than just hovered over it"): the person's own mouse presses — left,
//! right, middle — with when and where, heard by the keyboard hook's mouse
//! hook (`input_hook`, as computer use's take-over is). Only while a
//! recording runs; never a key, never what's typed.
//!
//! **Claude's own clicks too** (computer use's, `computer/input.rs` `run`;
//! an element clicked through its own pattern at its middle,
//! `computer/elements.rs`): the hook never hears them (they're injected), so
//! they're noted as they're sent, marked Claude's — its own recordings and
//! the person's get the same looks after a click (12 Dec 2026, the
//! maintainer: recordings "always consistent, 100% reliable").
//!
//! The capture looks at the screen just after each (`capture.rs`), the keeper
//! keeps that frame with a ring where the click was even if nothing changed
//! (`frames.rs`), and the recording lists them on the frames' clock.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;

static ON: AtomicBool = AtomicBool::new(false);
/// One click heard: when, which button, where on the virtual desktop
/// (physical pixels), and whether it was Claude's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Heard {
    pub at: Instant,
    pub button: &'static str,
    pub x: i32,
    pub y: i32,
    pub claude: bool,
}

/// The clicks since the recording started.
static CLICKS: Mutex<Vec<Heard>> = Mutex::new(Vec::new());

fn note(button: &'static str, x: i32, y: i32, claude: bool) {
    if ON.load(Ordering::Relaxed) {
        CLICKS.lock().unwrap_or_else(|p| p.into_inner()).push(Heard { at: Instant::now(), button, x, y, claude });
    }
}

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
        note(button, x, y, false);
    }
}

/// **Claude pressed a button** at `(x, y)` (physical, the virtual desktop):
/// noted while a recording runs, as the person's are.
pub fn claude_click(button: &'static str, x: i32, y: i32) {
    note(button, x, y, true);
}

/// A recording starts listening for clicks (the old ones forgotten).
pub fn begin() {
    CLICKS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    ON.store(true, Ordering::SeqCst);
}

/// The recording stopped: every click it heard.
pub fn end() -> Vec<Heard> {
    ON.store(false, Ordering::SeqCst);
    std::mem::take(&mut *CLICKS.lock().unwrap_or_else(|p| p.into_inner()))
}

/// The latest click (when, where).
pub fn latest() -> Option<(Instant, i32, i32)> {
    CLICKS.lock().unwrap_or_else(|p| p.into_inner()).last().map(|c| (c.at, c.x, c.y))
}

/// Test mode: a click "heard" now, at `(x, y)` on the virtual desktop.
#[cfg(debug_assertions)]
pub fn stage(x: i32, y: i32) {
    note("left", x, y, false);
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
