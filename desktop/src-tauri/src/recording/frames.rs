//! **The frames a model sees** of a recording (pure): a model can't watch
//! a video, so while it records Yap looks at the picture every
//! [`SAMPLE_MS`] and keeps a still each time something changed ("one every
//! half second or so", as Claude asked for it), named by when it was
//! ("0:03.5"). Unchanged stretches keep nothing: a minute of a still screen
//! is one frame, a tour clicking through five pages is five or more.
//!
//! - **Changed**: both pictures shrunk to a small grey [`Signature`]
//!   ([`SIG_W`] × [`SIG_H`]), compared block by block: a tooltip or a
//!   counter changing is a change ([`BLOCK_DIFF`] in any block), the
//!   cursor alone moving a few pixels isn't.
//! - **The size**: a frame is kept at most [`MAX_EDGE`] on its long side
//!   (text and layout read well; small enough that a question's frames
//!   go without being made smaller again).
//! - **To a model whose request holds only so many pictures**
//!   ([`pick_for_model`]): the frames that differ most, by each one's
//!   [`look`] (16 × 9 grey cells), always the first and the last; alike ones
//!   spread over the recording. Spreading evenly sent three of one page and
//!   none of others (12 Dec 2026, Claude: "Choosing the frames that differ
//!   most would show more pages for the same number of pictures").

use serde::{Deserialize, Serialize};

/// How often the picture is looked at while recording.
pub const SAMPLE_MS: u64 = 500;
/// …and in a burst, after it changed (a third-of-a-second animation was
/// missed between two half-second looks, 12 Dec 2026).
pub const BURST_MS: u64 = 100;
/// How long a burst lasts after the last change.
pub const BURST_FOR_MS: u64 = 1_000;
/// A click is looked at this long after it, ringed (the app has answered
/// by then: at 150 ms the look came just before the page changed, 12 Dec
/// 2026, a real recording).
pub const AFTER_CLICK_MS: u64 = 300;
/// …and a burst of looks follows a click this long, so what it opened is
/// caught whenever it shows.
pub const CLICK_BURST_MS: u64 = 1_000;
/// The most frames a recording keeps: past it, the frame most like its
/// neighbours goes ([`most_alike`]), never the first or the last.
pub const MAX_FRAMES: usize = 80;
/// The box round the pointer a change inside of doesn't count (the cursor
/// alone moving kept ten frames of one screen, 12 Dec 2026).
pub const CURSOR_BOX: u32 = 48;
/// A kept frame's longest side, in pixels: the video's own size, so a
/// frame is the screen's pixels (a 1280 cap shrank one-pixel strokes of
/// small text away: "picked" read "p cked", 12 Dec 2026). A request's
/// copies are fitted to the provider anyway.
pub const MAX_EDGE: u32 = 1920;
/// A frame's [`look`]: grey cells, to tell frames apart when picking.
pub const LOOK_W: usize = 16;
pub const LOOK_H: usize = 9;

/// The contact sheet's tile width and columns: 16 frames a sheet.
pub const TILE_W: u32 = 400;
pub const SHEET_COLS: usize = 4;
pub const PER_SHEET: usize = 16;
/// The signature's size: a 16:9 picture's blocks come out square.
pub const SIG_W: usize = 96;
pub const SIG_H: usize = 54;
/// Blocks the signature is compared in (each [`BLOCK`] × [`BLOCK`] cells).
const BLOCK: usize = 6;
/// A block whose cells differ this much on average (of 255) has changed.
pub const BLOCK_DIFF: f32 = 10.0;
/// The whole picture differing this much on average has changed (a fade).
pub const MEAN_DIFF: f32 = 2.0;

/// One kept frame: when it was, its file (in the recording's `frames/`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub t_ms: u64,
    pub file: String,
    pub width: u32,
    pub height: u32,
    /// "burst" (looked at while it was changing fast) | "click" (just after
    /// a click, ringed) | "" .
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mark: String,
    /// Its [`look`] (empty: an older recording's frame).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub look: Vec<u8>,
    /// Which of the message's pictures it came as, from 1 (the index says).
    #[serde(skip)]
    pub picture: Option<usize>,
}

/// **A frame's look**: an RGBA picture (`w` × `h`) as [`LOOK_W`] ×
/// [`LOOK_H`] grey cells, each the average of what it covers. Pure.
pub fn look(rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(LOOK_W * LOOK_H);
    for cy in 0..LOOK_H {
        let (y0, y1) = (cy * h / LOOK_H, ((cy + 1) * h / LOOK_H).max(cy * h / LOOK_H + 1).min(h));
        for cx in 0..LOOK_W {
            let (x0, x1) = (cx * w / LOOK_W, ((cx + 1) * w / LOOK_W).max(cx * w / LOOK_W + 1).min(w));
            let (mut sum, mut n) = (0u64, 0u64);
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y * w + x) * 4;
                    sum += (u64::from(rgba[i]) * 299 + u64::from(rgba[i + 1]) * 587 + u64::from(rgba[i + 2]) * 114) / 1000;
                    n += 1;
                }
            }
            out.push((sum / n.max(1)) as u8);
        }
    }
    out
}

/// A look as text (for the recording's file), and back. Pure.
pub fn look_hex(look: &[u8]) -> String {
    look.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn look_from_hex(s: &str) -> Vec<u8> {
    if s.len() != LOOK_W * LOOK_H * 2 {
        return Vec::new();
    }
    (0..s.len()).step_by(2).map_while(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

/// **When to look at the picture** (pure; the capture's loop and
/// `record-replay` both ask it): every [`SAMPLE_MS`], every [`BURST_MS`] in
/// a burst, only at a picture newer than the last looked at; and
/// [`AFTER_CLICK_MS`] after a click whatever, ringed.
#[derive(Debug, Default)]
pub struct Sampler {
    next: u64,
    click_due: Option<(u64, (i32, i32))>,
    sampled: Option<u64>,
}

impl Sampler {
    /// A click at `at_ms` (the loop's clock), `at` where: looked at soon
    /// after. Gives when the burst it starts ends.
    pub fn click(&mut self, at_ms: u64, at: (i32, i32)) -> u64 {
        self.click_due = Some((at_ms + AFTER_CLICK_MS, at));
        at_ms + CLICK_BURST_MS
    }

    /// At `now_ms` (`burst`: in one), the newest picture from `latest_ms`
    /// (its own moment): look at it now? Gives its moment — a click's look
    /// at now, the picture unchanged since — and the click it's after.
    pub fn look(&mut self, now_ms: u64, burst: bool, latest_ms: Option<u64>) -> Option<(u64, Option<(i32, i32)>)> {
        let clicked = self.click_due.filter(|(due, _)| now_ms >= *due).map(|(_, at)| at);
        if now_ms < self.next && clicked.is_none() {
            return None;
        }
        if clicked.is_some() {
            self.click_due = None;
        }
        let every = if burst { BURST_MS } else { SAMPLE_MS };
        self.next = now_ms - now_ms % every + every;
        let latest = latest_ms?;
        if self.sampled == Some(latest) && clicked.is_none() {
            return None;
        }
        self.sampled = Some(latest);
        Some((if clicked.is_some() { now_ms.max(latest) } else { latest }, clicked))
    }

    /// The picture from `latest_ms` hasn't been looked at.
    pub fn unseen(&self, latest_ms: u64) -> bool {
        self.sampled != Some(latest_ms)
    }
}

/// A kept frame as the [`Collector`] remembers it.
#[derive(Debug, Clone)]
pub struct Remembered {
    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    pub t_ms: u64,
    pub look: Vec<u8>,
    pub click: bool,
}

/// What [`Collector::offer`] decided: keep the picture? did it change (a
/// burst follows)? and which kept frame goes to make room (an index into
/// the frames before this one; never the first).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taken {
    pub keep: bool,
    pub changed: bool,
    pub drop: Option<usize>,
}

/// **What a recording keeps** of the pictures looked at (pure; the
/// recorder and `record-replay` both): each that changed from the last one
/// kept ([`Keeper`]) or comes just after a click; past [`MAX_FRAMES`], the
/// one most like its neighbours goes ([`most_alike`]) — a burst's near
/// copies before any screen of its own. Spreading by time instead (every
/// other one gone, the rest half as often) lost whole screens shown for a
/// second or two, 12 Dec 2026.
#[derive(Debug, Default)]
pub struct Collector {
    keeper: Keeper,
    pub kept: Vec<Remembered>,
}

impl Collector {
    pub fn offer(&mut self, bgra: &[u8], w: usize, h: usize, t_ms: u64, cursor: Option<(u32, u32)>, click: bool) -> Taken {
        let offer = self.keeper.offer_at(bgra, w, h, cursor, click);
        if !offer.keep {
            return Taken { keep: false, changed: offer.changed, drop: None };
        }
        self.kept.push(Remembered { t_ms, look: look(bgra, w as u32, h as u32), click });
        let drop = (self.kept.len() > MAX_FRAMES).then(|| most_alike(&self.kept)).flatten();
        if let Some(i) = drop {
            self.kept.remove(i);
        }
        Taken { keep: true, changed: offer.changed, drop }
    }
}

/// A click's frame counts this much more apart from its neighbours when
/// one has to go: it shows where the person clicked.
const CLICK_WORTH: f32 = 6.0;

/// **The kept frame that says least**: the one most like a neighbour (by
/// [`look`]), a click's worth a little more, never the first or the last.
/// Pure.
pub fn most_alike(kept: &[Remembered]) -> Option<usize> {
    (1..kept.len().saturating_sub(1))
        .map(|i| {
            let near = apart(&kept[i].look, &kept[i - 1].look).min(apart(&kept[i].look, &kept[i + 1].look));
            (i, near + if kept[i].click { CLICK_WORTH } else { 0.0 })
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// How far apart two looks are: the mean difference of their cells.
fn apart(a: &[u8], b: &[u8]) -> f32 {
    a.iter().zip(b).map(|(x, y)| f32::from(x.abs_diff(*y))).sum::<f32>() / a.len().max(1) as f32
}

/// A picture shrunk to grey cells, to tell whether it changed.
#[derive(Debug, Clone, PartialEq)]
pub struct Signature(pub Vec<u8>);

/// The grey signature of a BGRA picture (`w` × `h`, tightly packed): each
/// cell the average of the pixels it covers.
pub fn signature(bgra: &[u8], w: usize, h: usize) -> Signature {
    let mut out = vec![0u8; SIG_W * SIG_H];
    if w == 0 || h == 0 || bgra.len() < w * h * 4 {
        return Signature(out);
    }
    for cy in 0..SIG_H {
        let (y0, y1) = (cy * h / SIG_H, ((cy + 1) * h / SIG_H).max(cy * h / SIG_H + 1).min(h));
        for cx in 0..SIG_W {
            let (x0, x1) = (cx * w / SIG_W, ((cx + 1) * w / SIG_W).max(cx * w / SIG_W + 1).min(w));
            // Every other pixel each way is plenty for an average.
            let (mut sum, mut n) = (0u64, 0u64);
            for y in (y0..y1).step_by(2) {
                let row = y * w * 4;
                for x in (x0..x1).step_by(2) {
                    let p = row + x * 4;
                    // BGRA → luma (Rec. 601, integer).
                    let l = (u64::from(bgra[p]) * 29 + u64::from(bgra[p + 1]) * 150 + u64::from(bgra[p + 2]) * 77) >> 8;
                    sum += l;
                    n += 1;
                }
            }
            out[cy * SIG_W + cx] = sum.checked_div(n).unwrap_or(0) as u8;
        }
    }
    Signature(out)
}

/// Has the picture changed between `a` and `b`: any block's cells moved
/// [`BLOCK_DIFF`] on average, or the whole picture [`MEAN_DIFF`].
#[cfg(test)]
pub fn changed(a: &Signature, b: &Signature) -> bool {
    changed_except(a, b, &[])
}

/// The signature's cells a `w` × `h` picture's box round `(x, y)` covers
/// (the pointer's: [`CURSOR_BOX`]). Pure.
pub fn cells_round(x: u32, y: u32, w: u32, h: u32) -> Vec<usize> {
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let half = CURSOR_BOX / 2;
    let (x0, x1) = (x.saturating_sub(half), (x + half).min(w - 1));
    let (y0, y1) = (y.saturating_sub(half), (y + half).min(h - 1));
    let cx = |px: u32| (px as usize * SIG_W / w as usize).min(SIG_W - 1);
    let cy = |py: u32| (py as usize * SIG_H / h as usize).min(SIG_H - 1);
    let mut out = Vec::new();
    for row in cy(y0)..=cy(y1) {
        for col in cx(x0)..=cx(x1) {
            out.push(row * SIG_W + col);
        }
    }
    out
}

/// [`changed`], the cells in `ignore` left out of it (where the pointer is
/// in either picture).
pub fn changed_except(a: &Signature, b: &Signature, ignore: &[usize]) -> bool {
    if a.0.len() != b.0.len() {
        return true;
    }
    let skip: std::collections::HashSet<usize> = ignore.iter().copied().collect();
    let diff = |i: usize| if skip.contains(&i) { 0.0 } else { f32::from(a.0[i].abs_diff(b.0[i])) };
    let total: f32 = (0..a.0.len()).map(diff).sum();
    if total / a.0.len() as f32 >= MEAN_DIFF {
        return true;
    }
    for by in (0..SIG_H).step_by(BLOCK) {
        for bx in (0..SIG_W).step_by(BLOCK) {
            let (mut sum, mut n) = (0.0, 0.0);
            for y in by..(by + BLOCK).min(SIG_H) {
                for x in bx..(bx + BLOCK).min(SIG_W) {
                    sum += diff(y * SIG_W + x);
                    n += 1.0;
                }
            }
            if n > 0.0 && sum / n >= BLOCK_DIFF {
                return true;
            }
        }
    }
    false
}

/// **Which pictures to keep**, in the order they come: the first, then each
/// one that [`changed`] from the last one kept — the pointer alone moving
/// never counts — and one just after a click even if nothing changed.
#[derive(Debug, Default)]
pub struct Keeper {
    last: Option<Signature>,
    /// Where the pointer was in the last one kept (frame pixels).
    last_cursor: Option<(u32, u32)>,
}

/// What [`Keeper::offer`] decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    pub keep: bool,
    /// The picture itself changed (not only a click): a burst follows.
    pub changed: bool,
}

impl Keeper {
    /// Keep this picture (BGRA, `w` × `h`)? (`record-dump`'s and the tests'.)
    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    pub fn offer(&mut self, bgra: &[u8], w: usize, h: usize) -> bool {
        self.offer_at(bgra, w, h, None, false).keep
    }

    /// [`offer`](Keeper::offer), with where the pointer is and whether it
    /// was just clicked.
    pub fn offer_at(&mut self, bgra: &[u8], w: usize, h: usize, cursor: Option<(u32, u32)>, click: bool) -> Offer {
        let sig = signature(bgra, w, h);
        let mut ignore = Vec::new();
        for c in [cursor, self.last_cursor].into_iter().flatten() {
            ignore.extend(cells_round(c.0, c.1, w as u32, h as u32));
        }
        let first = self.last.is_none();
        let changed = self.last.as_ref().is_none_or(|last| changed_except(last, &sig, &ignore));
        let keep = changed || click;
        if keep {
            self.last = Some(sig);
            self.last_cursor = cursor;
        }
        Offer { keep, changed: changed && !first }
    }
}

/// A ring where a click was (RGBA, `w` × `h`), Yap's recording red, so a
/// press reads apart from a hover. Pure.
pub fn ring(rgba: &mut [u8], w: u32, h: u32, cx: u32, cy: u32) {
    let (r_out, r_in) = (14.0f32, 10.5f32);
    let reach = r_out.ceil() as i64;
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            let d = ((dx * dx + dy * dy) as f32).sqrt();
            if d > r_out || d < r_in {
                continue;
            }
            let (x, y) = (i64::from(cx) + dx, i64::from(cy) + dy);
            if x < 0 || y < 0 || x >= i64::from(w) || y >= i64::from(h) {
                continue;
            }
            let i = ((y as u32 * w + x as u32) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&[0xE5, 0x48, 0x4D, 0xFF]);
        }
    }
}

/// A frame as a contact sheet's tile: [`TILE_W`] wide (its shape kept),
/// RGBA. Pure.
pub fn tile(rgba: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    let tw = TILE_W.min(w).max(1);
    let th = ((u64::from(h) * u64::from(tw) / u64::from(w.max(1))) as u32).max(1);
    (shrink(rgba, w, h, tw, th), tw, th)
}

/// **A contact sheet**: up to [`PER_SHEET`] tiles in [`SHEET_COLS`] columns,
/// each with its moment in its corner (a burst's in orange), RGBA. Pure.
pub fn sheet(tiles: &[(Vec<u8>, u32, u32, u64, &str)]) -> (Vec<u8>, u32, u32) {
    let tw = tiles.iter().map(|t| t.1).max().unwrap_or(1);
    let th = tiles.iter().map(|t| t.2).max().unwrap_or(1);
    let gap = 4u32;
    let cols = SHEET_COLS.min(tiles.len().max(1)) as u32;
    let rows = (tiles.len() as u32).div_ceil(cols).max(1);
    let (sw, sh) = (cols * tw + (cols + 1) * gap, rows * th + (rows + 1) * gap);
    let mut out = vec![0u8; (sw * sh * 4) as usize];
    for px in out.as_chunks_mut::<4>().0 {
        *px = [24, 24, 24, 255];
    }
    for (i, (rgba, w, h, t_ms, mark)) in tiles.iter().enumerate() {
        let (col, row) = (i as u32 % cols, i as u32 / cols);
        let (ox, oy) = (gap + col * (tw + gap), gap + row * (th + gap));
        for y in 0..*h {
            let src = (y * w * 4) as usize;
            let dst = (((oy + y) * sw + ox) * 4) as usize;
            out[dst..dst + (*w * 4) as usize].copy_from_slice(&rgba[src..src + (*w * 4) as usize]);
        }
        let colour = if *mark == "burst" { [0xF2, 0x9A, 0x2E, 0xFF] } else { [0xF5, 0xF5, 0xF5, 0xFF] };
        label(&mut out, sw, ox + 3, oy + 3, &stamp(*t_ms), colour);
    }
    (out, sw, sh)
}

/// The digits, ':' and '.' as 3 × 5 pixels, each row three bits.
fn glyph(c: char) -> [u8; 5] {
    match c {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [7, 1, 7, 4, 7],
        '3' => [7, 1, 7, 1, 7],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 7, 1, 7],
        '6' => [7, 4, 7, 5, 7],
        '7' => [7, 1, 1, 1, 1],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 7],
        ':' => [0, 2, 0, 2, 0],
        '.' => [0, 0, 0, 0, 2],
        _ => [0; 5],
    }
}

/// `text` drawn at 3× on a dark plate at (x, y). Pure.
fn label(rgba: &mut [u8], w: u32, x: u32, y: u32, text: &str, colour: [u8; 4]) {
    const S: u32 = 3;
    let n = text.chars().count() as u32;
    let (pw, ph) = (n * 4 * S + 2 * S, 5 * S + 2 * S);
    let h = rgba.len() as u32 / 4 / w.max(1);
    let mut put = |px: u32, py: u32, c: [u8; 4]| {
        if px < w && py < h {
            let i = ((py * w + px) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&c);
        }
    };
    for py in 0..ph {
        for px in 0..pw {
            put(x + px, y + py, [0, 0, 0, 200]);
        }
    }
    for (i, c) in text.chars().enumerate() {
        let g = glyph(c);
        for (row, bits) in g.iter().enumerate() {
            for col in 0..3u32 {
                if bits & (4 >> col) != 0 {
                    for sy in 0..S {
                        for sx in 0..S {
                            put(x + S + (i as u32 * 4 + col) * S + sx, y + S + row as u32 * S + sy, colour);
                        }
                    }
                }
            }
        }
    }
}

/// BGRA → RGBA, in place.
pub fn to_rgba(mut px: Vec<u8>) -> Vec<u8> {
    for p in px.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    px
}

/// The size a `w` × `h` frame is kept at: at most [`MAX_EDGE`] on its long
/// side, never bigger than it was.
pub fn kept_size(w: u32, h: u32) -> (u32, u32) {
    let long = w.max(h);
    if long <= MAX_EDGE || long == 0 {
        return (w, h);
    }
    let s = f64::from(MAX_EDGE) / f64::from(long);
    (((f64::from(w) * s).round() as u32).max(1), ((f64::from(h) * s).round() as u32).max(1))
}

/// A BGRA picture shrunk to `tw` × `th` (each output pixel the average of
/// the source pixels it covers: text stays legible). The same size: as it is.
pub fn shrink(bgra: &[u8], w: u32, h: u32, tw: u32, th: u32) -> Vec<u8> {
    let (w, h, tw, th) = (w as usize, h as usize, tw as usize, th as usize);
    if (w, h) == (tw, th) || tw == 0 || th == 0 {
        return bgra.to_vec();
    }
    let mut out = vec![0u8; tw * th * 4];
    for ty in 0..th {
        let (y0, y1) = (ty * h / th, ((ty + 1) * h / th).max(ty * h / th + 1).min(h));
        for tx in 0..tw {
            let (x0, x1) = (tx * w / tw, ((tx + 1) * w / tw).max(tx * w / tw + 1).min(w));
            let mut sum = [0u32; 4];
            let mut n = 0u32;
            for y in y0..y1 {
                let row = y * w * 4;
                for x in x0..x1 {
                    let p = row + x * 4;
                    for c in 0..4 {
                        sum[c] += u32::from(bgra[p + c]);
                    }
                    n += 1;
                }
            }
            let o = (ty * tw + tx) * 4;
            for c in 0..4 {
                out[o + c] = (sum[c] / n.max(1)) as u8;
            }
        }
    }
    out
}

/// "0:03.5" (minutes, seconds, a tenth), "1:02:03.5" past an hour.
pub fn stamp(t_ms: u64) -> String {
    let tenths = t_ms / 100;
    let (h, m, s, d) = (tenths / 36_000, tenths / 600 % 60, tenths / 10 % 60, tenths % 10);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}.{d}")
    } else {
        format!("{m}:{s:02}.{d}")
    }
}

/// A kept frame's file name: its number and its time ("0007-0m03.5s.png"),
/// so a folder listing reads in order and says when each was
/// (`record-dump`'s frames).
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub fn file_name(n: usize, t_ms: u64) -> String {
    let tenths = t_ms / 100;
    format!("{n:04}-{}m{:02}.{}s.png", tenths / 600, tenths / 10 % 60, tenths % 10)
}

/// The frames for a model that takes at most `budget` pictures: all of
/// them if they fit, else the first and the last and then, one at a time,
/// the frame least like any picked so far (by [`look`]); frames as alike
/// (within a grey level) go to the one furthest in time from those picked.
/// Frames without a look (an older recording's): spread evenly. In order.
pub fn pick_for_model(kept: &[Kept], budget: usize) -> Vec<Kept> {
    if kept.len() <= budget {
        return kept.to_vec();
    }
    let last = kept.len() - 1;
    match budget {
        0 => Vec::new(),
        1 => vec![kept[last].clone()],
        _ if kept.iter().any(|k| k.look.len() != LOOK_W * LOOK_H) => {
            let mut picked: Vec<usize> = (0..budget).map(|i| i * last / (budget - 1)).collect();
            picked.dedup();
            picked.into_iter().map(|i| kept[i].clone()).collect()
        }
        _ => {
            let mut picked = vec![0, last];
            // Each frame's distance to the nearest picked, in look and in time.
            let mut near: Vec<f32> = kept.iter().map(|k| apart(&k.look, &kept[0].look).min(apart(&k.look, &kept[last].look))).collect();
            let gap = |i: usize, picked: &[usize]| picked.iter().map(|&p| kept[i].t_ms.abs_diff(kept[p].t_ms)).min().unwrap_or(0);
            while picked.len() < budget {
                let next = (0..kept.len())
                    .filter(|i| !picked.contains(i))
                    .max_by_key(|&i| (near[i].round() as u32, gap(i, &picked)))
                    .unwrap_or(0);
                picked.push(next);
                for (i, n) in near.iter_mut().enumerate() {
                    *n = n.min(apart(&kept[i].look, &kept[next].look));
                }
            }
            picked.sort_unstable();
            picked.into_iter().map(|i| kept[i].clone()).collect()
        }
    }
}

/// The index a model reads first: one line a frame, when it was and its
/// file, then the video's own file — what to open for which moment.
pub fn index_text(kept: &[Kept], duration_ms: u64, video: &str) -> String {
    let mut out = format!(
        "Screen recording, {} long: {} frame{} kept, one each time the picture changed (looked at every {} ms).\n",
        stamp(duration_ms),
        kept.len(),
        if kept.len() == 1 { "" } else { "s" },
        SAMPLE_MS
    );
    for k in kept {
        let mark = match k.mark.as_str() {
            "burst" => "  (in a burst: it was changing fast)",
            "click" => "  (just after a click, ringed)",
            _ => "",
        };
        let picture = k.picture.map(|n| format!("  [picture {n}]")).unwrap_or_default();
        out.push_str(&format!("{}  {}{mark}{picture}\n", stamp(k.t_ms), k.file));
    }
    out.push_str(&format!("Video (MP4): {video}\n"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: usize, h: usize, v: u8) -> Vec<u8> {
        let mut p = vec![v; w * h * 4];
        for a in p.as_chunks_mut::<4>().0 {
            a[3] = 255;
        }
        p
    }

    fn paint(p: &mut [u8], w: usize, x0: usize, y0: usize, x1: usize, y1: usize, v: u8) {
        for y in y0..y1 {
            for x in x0..x1 {
                let i = (y * w + x) * 4;
                p[i] = v;
                p[i + 1] = v;
                p[i + 2] = v;
            }
        }
    }

    #[test]
    fn a_change_in_one_corner_counts_and_the_same_picture_does_not() {
        let (w, h) = (960, 540);
        let a = solid(w, h, 40);
        let mut b = a.clone();
        assert!(!changed(&signature(&a, w, h), &signature(&b, w, h)));
        // A tooltip-sized box (about 60 × 60) appears in a corner.
        paint(&mut b, w, 880, 470, 940, 530, 230);
        assert!(changed(&signature(&a, w, h), &signature(&b, w, h)));
    }

    #[test]
    fn a_cursor_sized_speck_is_not_a_change_but_a_fade_is() {
        let (w, h) = (1920, 1080);
        let a = solid(w, h, 100);
        let mut b = a.clone();
        // A 12 × 18 pointer.
        paint(&mut b, w, 500, 500, 512, 518, 255);
        assert!(!changed(&signature(&a, w, h), &signature(&b, w, h)));
        // The whole screen a little darker (a fade).
        let c = solid(w, h, 96);
        assert!(changed(&signature(&a, w, h), &signature(&c, w, h)));
    }

    #[test]
    fn the_keeper_keeps_the_first_and_each_change_only() {
        let (w, h) = (192, 108);
        let a = solid(w, h, 40);
        let mut b = a.clone();
        paint(&mut b, w, 0, 0, 96, 108, 220);
        let mut k = Keeper::default();
        assert!(k.offer(&a, w, h));
        assert!(!k.offer(&a, w, h));
        assert!(k.offer(&b, w, h));
        assert!(!k.offer(&b, w, h));
        assert!(k.offer(&a, w, h));
        assert_eq!(to_rgba(vec![1, 2, 3, 4]), vec![3, 2, 1, 4]);
    }

    #[test]
    fn the_pointer_moving_alone_is_no_change_and_a_click_is_kept() {
        let (w, h) = (960, 540);
        let a = solid(w, h, 40);
        let mut b = a.clone();
        // A pointer-sized speck moved — a big one, past the speck threshold.
        paint(&mut b, w, 400, 300, 430, 330, 250);
        let mut k = Keeper::default();
        assert!(k.offer_at(&a, w, h, Some((100, 100)), false).keep);
        let moved = k.offer_at(&b, w, h, Some((415, 315)), false);
        assert!(!moved.keep, "the cursor alone moved");
        // The same picture, clicked: kept, but no change (no burst).
        let clicked = k.offer_at(&b, w, h, Some((415, 315)), true);
        assert_eq!(clicked, Offer { keep: true, changed: false });
        // A real change elsewhere: kept, and a change.
        let mut c = b.clone();
        paint(&mut c, w, 0, 0, 200, 200, 200);
        assert_eq!(k.offer_at(&c, w, h, Some((415, 315)), false), Offer { keep: true, changed: true });
    }

    #[test]
    fn a_click_is_ringed_and_a_sheet_lays_tiles_out_with_their_moments() {
        let (w, h) = (40u32, 40u32);
        let mut px = vec![0u8; (w * h * 4) as usize];
        ring(&mut px, w, h, 20, 20);
        let at = |x: u32, y: u32| px[((y * w + x) * 4) as usize];
        assert_eq!(at(20 + 12, 20), 0xE5, "on the ring");
        assert_eq!(at(20, 20), 0, "its middle left as it was");
        let t = tile(&vec![128u8; 800 * 600 * 4], 800, 600);
        assert_eq!((t.1, t.2), (400, 300));
        let tiles: Vec<(Vec<u8>, u32, u32, u64, &str)> = (0..6).map(|i| (t.0.clone(), 400, 300, i * 1000, "")).collect();
        let (_, sw, sh) = sheet(&tiles);
        assert_eq!((sw, sh), (4 * 400 + 5 * 4, 2 * 300 + 3 * 4));
    }

    #[test]
    fn frames_keep_their_shape_under_the_long_edge() {
        assert_eq!(kept_size(1280, 720), (1280, 720));
        assert_eq!(kept_size(1920, 1080), (1920, 1080));
        assert_eq!(kept_size(2560, 1440), (1920, 1080));
        assert_eq!(kept_size(3840, 400), (1920, 200));
    }

    #[test]
    fn shrinking_averages_the_pixels_it_covers() {
        // 4 × 2: left half black, right half white → 2 × 1: black, white.
        let mut p = solid(4, 2, 0);
        paint(&mut p, 4, 2, 0, 4, 2, 255);
        let s = shrink(&p, 4, 2, 2, 1);
        assert_eq!(&s[0..3], &[0, 0, 0]);
        assert_eq!(&s[4..7], &[255, 255, 255]);
        assert_eq!(shrink(&p, 4, 2, 4, 2), p);
    }

    #[test]
    fn times_and_names_read_in_order() {
        assert_eq!(stamp(0), "0:00.0");
        assert_eq!(stamp(3_540), "0:03.5");
        assert_eq!(stamp(62_000), "1:02.0");
        assert_eq!(stamp(3_723_400), "1:02:03.4");
        assert_eq!(file_name(7, 3_540), "0007-0m03.5s.png");
        assert_eq!(file_name(12, 125_000), "0012-2m05.0s.png");
    }

    #[test]
    fn a_model_gets_the_first_the_last_and_an_even_spread() {
        let kept: Vec<Kept> = (0..10).map(|i| Kept { t_ms: i * 1000, file: format!("{i}"), width: 1, height: 1, ..Default::default() }).collect();
        assert_eq!(pick_for_model(&kept, 20).len(), 10);
        let four: Vec<u64> = pick_for_model(&kept, 4).iter().map(|k| k.t_ms).collect();
        assert_eq!(four, vec![0, 3000, 6000, 9000]);
        assert_eq!(pick_for_model(&kept, 1)[0].t_ms, 9000);
        assert!(pick_for_model(&kept, 0).is_empty());
    }

    #[test]
    fn a_model_gets_the_frames_that_differ_most() {
        // A tour: Talents, Talents, Talents, Best in slot, Talents, Instances, Instances, Talents
        // (each page its own look; a frame of a page again its look again, a grey level off).
        let page = |p: u8, jitter: u8| vec![p * 40 + jitter; LOOK_W * LOOK_H];
        let tour = [(0, 0), (0, 1), (0, 0), (2, 0), (0, 1), (4, 0), (4, 1), (0, 0)];
        let kept: Vec<Kept> = tour.iter().enumerate().map(|(i, &(p, j))| Kept { t_ms: i as u64 * 1000, file: format!("{i}"), look: page(p, j), ..Default::default() }).collect();
        let pages = |picked: Vec<Kept>| picked.iter().map(|k| k.look[0] / 40).collect::<Vec<u8>>();
        // The first and the last (both Talents), then the page least like them: Instances.
        assert_eq!(pages(pick_for_model(&kept, 3)), vec![0, 4, 0]);
        // …and Best in slot: every page, no Talents twice more.
        assert_eq!(pages(pick_for_model(&kept, 4)), vec![0, 2, 4, 0]);
        // All alike: spread in time.
        let alike: Vec<Kept> = (0..9).map(|i| Kept { t_ms: i * 1000, file: format!("{i}"), look: page(1, 0), ..Default::default() }).collect();
        let spread: Vec<u64> = pick_for_model(&alike, 3).iter().map(|k| k.t_ms).collect();
        assert_eq!(spread, vec![0, 4000, 8000]);
        // A look kept as text and read back.
        let l = page(3, 2);
        assert_eq!(look_from_hex(&look_hex(&l)), l);
        assert!(look_from_hex("zz").is_empty());
        // A picture's look: its cells' grey.
        let rgba: Vec<u8> = (0..32 * 18).flat_map(|i| if i % 32 < 16 { [255, 255, 255, 255] } else { [0, 0, 0, 255] }).collect();
        let l = look(&rgba, 32, 18);
        assert_eq!(l.len(), LOOK_W * LOOK_H);
        assert_eq!((l[0], l[LOOK_W - 1]), (255, 0));
    }

    #[test]
    fn the_index_names_every_frame_and_the_video() {
        let kept = vec![
            Kept { t_ms: 0, file: "frames/0001-0m00.0s.png".into(), width: 1, height: 1, ..Default::default() },
            Kept { t_ms: 3_500, file: "frames/0002-0m03.5s.png".into(), width: 1, height: 1, mark: "burst".into(), ..Default::default() },
        ];
        let text = index_text(&kept, 7_000, "recording.mp4");
        assert!(text.starts_with("Screen recording, 0:07.0 long: 2 frames kept"));
        assert!(text.contains("0:03.5  frames/0002-0m03.5s.png  (in a burst: it was changing fast)"));
        assert!(text.ends_with("Video (MP4): recording.mp4\n"));
    }
}
