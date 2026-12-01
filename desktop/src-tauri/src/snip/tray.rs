//! **The snips waiting on the Yap bar** (1 Dec 2026, the maintainer: "take a
//! screenshot and then … it queues it into a little cool window with like an
//! animation. And then you can continue taking screenshots of different
//! things and then it all goes into the chat").
//!
//! Before, Shift as you let go kept the overlay up over the same frozen
//! picture, so a second shot could only be of the screen as it was at the
//! first. Now **Shift as you let go puts the shot here** (`overlay::Action::Keep`)
//! and the overlay goes: the screen is live again — scroll, switch windows —
//! and the snip shortcut (or the bar's ✂) takes the next, a fresh capture.
//! The bar shows them in a small tray over the pill, each popping in
//! (`lib/bar/SnipTray.svelte`).
//!
//! - **Out to Chat**: the next snip let go without Shift (them, then it, in
//!   order: `snip.rs` `finish`), or the tray's **Send to Chat**
//!   (`bar_action "snip-send"`): Chat's box, as one snip lands
//!   (`snip::hand_to_chat`), in the conversation the first one was for.
//! - **Dropped**: a shot's own ✕ (`snip-remove:<id>`), or the tray's ✕
//!   (`snip-clear`): their files deleted (`images::delete`).
//! - **Esc** in a snip with shots waiting cancels that snip only: they stay.
//!
//! In memory only, ids and sizes, never pixels (the PNGs are chat screenshots
//! in `chat-images/` already): a restart starts with none, and what was
//! waiting is swept with the chat screenshots' own retention.

use std::sync::Mutex;

use serde::Serialize;
use tauri::AppHandle;

use crate::chat::chats::ChatImage;

use super::Origin;

/// What's waiting: the shots, in order, the conversation the first one
/// was for and where it was asked from.
#[derive(Debug, Clone, Default)]
struct Tray {
    images: Vec<ChatImage>,
    conversation: Option<u64>,
    origin: Option<Origin>,
}

static TRAY: Mutex<Tray> = Mutex::new(Tray { images: Vec::new(), conversation: None, origin: None });

fn lock() -> std::sync::MutexGuard<'static, Tray> {
    TRAY.lock().unwrap_or_else(|p| p.into_inner())
}

/// A shot on the bar's tray, for its page (ids and sizes only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shot {
    pub id: String,
    pub w: u32,
    pub h: u32,
}

/// How many shots wait.
pub fn count() -> usize {
    lock().images.len()
}

/// The shots waiting, in order, for the bar's page (`bar::Status.snips`).
pub fn shown() -> Vec<Shot> {
    lock().images.iter().map(|i| Shot { id: i.id.clone(), w: i.w, h: i.h }).collect()
}

/// **A shot onto the tray** (Shift held as you let go): the first one sets
/// the conversation they all go to. How many wait now.
pub fn add(app: &AppHandle, image: ChatImage, conversation: Option<u64>, origin: Origin) -> usize {
    let n = {
        let mut t = lock();
        push(&mut t, image, conversation, origin)
    };
    tracing::info!(waiting = n, "snip: a shot waits on the bar");
    crate::bar::set_snips(app, n);
    n
}

/// [`add`]'s change to the tray. Pure.
fn push(t: &mut Tray, image: ChatImage, conversation: Option<u64>, origin: Origin) -> usize {
    if t.images.is_empty() {
        t.conversation = conversation;
        t.origin = Some(origin);
    }
    t.images.push(image);
    t.images.len()
}

/// **Every shot waiting, taken off the tray**, with the conversation and the
/// origin of the first: for Chat, with the snip that ends it. Empty: none.
pub fn take(app: &AppHandle) -> (Vec<ChatImage>, Option<u64>, Option<Origin>) {
    let taken = std::mem::take(&mut *lock());
    if !taken.images.is_empty() {
        crate::bar::set_snips(app, 0);
    }
    (taken.images, taken.conversation, taken.origin)
}

/// **The tray's Send to Chat**: every shot waiting into Chat's box, in
/// order, as a snip lands (the main window up on Chat). Whether any went.
pub fn send(app: &AppHandle) -> bool {
    let (images, conversation, origin) = take(app);
    if images.is_empty() {
        return false;
    }
    tracing::info!(shots = images.len(), "snip: the shots waiting on the bar sent to Chat");
    super::hand_to_chat(app, images, conversation, origin.unwrap_or(Origin::Bar), None);
    true
}

/// **The tray's ✕**: every shot waiting dropped, its file deleted.
pub fn clear(app: &AppHandle) {
    let (images, _, _) = take(app);
    if images.is_empty() {
        return;
    }
    let ids: Vec<String> = images.into_iter().map(|i| i.id).collect();
    super::images::delete(&ids);
    tracing::info!(shots = ids.len(), "snip: the shots waiting on the bar dropped");
}

/// **A shot's own ✕**: that one dropped, its file deleted. Whether it was
/// there.
pub fn remove(app: &AppHandle, id: &str) -> bool {
    let n = {
        let mut t = lock();
        let Some(n) = drop_one(&mut t, id) else { return false };
        n
    };
    super::images::delete(&[id.to_string()]);
    crate::bar::set_snips(app, n);
    tracing::info!(waiting = n, "snip: a shot waiting on the bar dropped");
    true
}

/// [`remove`]'s change to the tray: how many wait after, or `None` if `id`
/// wasn't there. The last one gone, the tray starts afresh. Pure.
fn drop_one(t: &mut Tray, id: &str) -> Option<usize> {
    let at = t.images.iter().position(|i| i.id == id)?;
    t.images.remove(at);
    if t.images.is_empty() {
        *t = Tray::default();
    }
    Some(t.images.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img(id: &str) -> ChatImage {
        ChatImage { id: id.into(), w: 200, h: 100, source: "snip".into(), ..Default::default() }
    }

    #[test]
    fn the_first_shot_says_where_they_all_go_and_they_wait_in_order() {
        let mut t = Tray::default();
        assert_eq!(push(&mut t, img("img_a"), Some(7), Origin::Shortcut), 1);
        // A later one never moves them (another chat on screen by then, another origin).
        assert_eq!(push(&mut t, img("img_b"), Some(9), Origin::Bar), 2);
        assert_eq!(t.conversation, Some(7));
        assert_eq!(t.origin, Some(Origin::Shortcut));
        assert_eq!(t.images.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["img_a", "img_b"]);
        // A new chat (no conversation yet) is a target too.
        let mut fresh = Tray::default();
        push(&mut fresh, img("img_c"), None, Origin::Voice);
        assert_eq!(fresh.conversation, None);
    }

    #[test]
    fn a_shot_dropped_leaves_the_rest_and_the_last_one_starts_afresh() {
        let mut t = Tray::default();
        push(&mut t, img("img_a"), Some(7), Origin::Shortcut);
        push(&mut t, img("img_b"), Some(7), Origin::Shortcut);
        assert_eq!(drop_one(&mut t, "img_x"), None, "not there");
        assert_eq!(drop_one(&mut t, "img_a"), Some(1));
        assert_eq!(t.images[0].id, "img_b");
        assert_eq!(t.conversation, Some(7));
        assert_eq!(drop_one(&mut t, "img_b"), Some(0));
        assert_eq!(t.conversation, None, "empty: the next one says where they go");
        assert_eq!(t.origin, None);
    }
}
