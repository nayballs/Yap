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
//!   ([`pick_for_model`]): spread evenly over the recording, always the
//!   first and the last.

use serde::{Deserialize, Serialize};

/// How often the picture is looked at while recording.
pub const SAMPLE_MS: u64 = 500;
/// A kept frame's longest side, in pixels: plenty for text and layout, and
/// a frame stays well under a request's share (a 1506 × 1078 game frame
/// was ~1 MB as PNG, 12 Dec 2026).
pub const MAX_EDGE: u32 = 1280;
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub t_ms: u64,
    pub file: String,
    pub width: u32,
    pub height: u32,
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
pub fn changed(a: &Signature, b: &Signature) -> bool {
    if a.0.len() != b.0.len() {
        return true;
    }
    let diff = |i: usize| f32::from(a.0[i].abs_diff(b.0[i]));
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
/// one that [`changed`] from the last one kept.
#[derive(Debug, Default)]
pub struct Keeper {
    last: Option<Signature>,
}

impl Keeper {
    /// Keep this picture (BGRA, `w` × `h`)?
    pub fn offer(&mut self, bgra: &[u8], w: usize, h: usize) -> bool {
        let sig = signature(bgra, w, h);
        let keep = self.last.as_ref().is_none_or(|last| changed(last, &sig));
        if keep {
            self.last = Some(sig);
        }
        keep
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
/// them if they fit, else spread evenly, the first and the last always.
pub fn pick_for_model(kept: &[Kept], budget: usize) -> Vec<Kept> {
    if kept.len() <= budget {
        return kept.to_vec();
    }
    match budget {
        0 => Vec::new(),
        1 => vec![kept[kept.len() - 1].clone()],
        _ => {
            let last = kept.len() - 1;
            let mut picked: Vec<usize> = (0..budget).map(|i| i * last / (budget - 1)).collect();
            picked.dedup();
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
        out.push_str(&format!("{}  {}\n", stamp(k.t_ms), k.file));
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
    fn frames_keep_their_shape_under_the_long_edge() {
        assert_eq!(kept_size(1280, 720), (1280, 720));
        assert_eq!(kept_size(1920, 1080), (1280, 720));
        assert_eq!(kept_size(1080, 1920), (720, 1280));
        assert_eq!(kept_size(3840, 400), (1280, 133));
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
        let kept: Vec<Kept> = (0..10).map(|i| Kept { t_ms: i * 1000, file: format!("{i}"), width: 1, height: 1 }).collect();
        assert_eq!(pick_for_model(&kept, 20).len(), 10);
        let four: Vec<u64> = pick_for_model(&kept, 4).iter().map(|k| k.t_ms).collect();
        assert_eq!(four, vec![0, 3000, 6000, 9000]);
        assert_eq!(pick_for_model(&kept, 1)[0].t_ms, 9000);
        assert!(pick_for_model(&kept, 0).is_empty());
    }

    #[test]
    fn the_index_names_every_frame_and_the_video() {
        let kept = vec![
            Kept { t_ms: 0, file: "frames/0001-0m00.0s.png".into(), width: 1, height: 1 },
            Kept { t_ms: 3_500, file: "frames/0002-0m03.5s.png".into(), width: 1, height: 1 },
        ];
        let text = index_text(&kept, 7_000, "recording.mp4");
        assert!(text.starts_with("Screen recording, 0:07.0 long: 2 frames kept"));
        assert!(text.contains("0:03.5  frames/0002-0m03.5s.png"));
        assert!(text.ends_with("Video (MP4): recording.mp4\n"));
    }
}
