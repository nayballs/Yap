//! `yap.exe record-replay --size <W>x<H> --fps <N> [--clicks <recording.json>]`
//! (debug builds): **a recording's frame keeping run again on a video**,
//! to see which screens it keeps. Raw BGRA frames come on stdin — from
//! ffmpeg, say: `ffmpeg -i rec.mp4 -vf scale=W:H -f rawvideo -pix_fmt bgra -`
//! — each the picture at its moment (frame `i` at `i / fps`). The same
//! [`Sampler`] and [`Collector`] as the recorder decide when to look and
//! what to keep; `--clicks` takes a recording's `.json` and its clicks are
//! clicked at their moments (scaled to `--size`). Prints the frames kept
//! (`tMs`, `mark`) as JSON. The pointer isn't known, so its moving counts
//! as a change here (the recorder leaves it out). Nothing of Yap starts.

use std::io::Read;

use super::frames::{Collector, Sampler, BURST_FOR_MS};

pub fn main(args: Vec<String>) -> i32 {
    let mut size: Option<(usize, usize)> = None;
    let mut fps = 30u64;
    let mut clicks_from: Option<String> = None;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--size" => size = it.next().and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))),
            "--fps" => fps = it.next().and_then(|s| s.parse().ok()).unwrap_or(30),
            "--clicks" => clicks_from = it.next(),
            _ => {}
        }
    }
    let Some((w, h)) = size else {
        eprintln!("usage: ffmpeg … -f rawvideo -pix_fmt bgra - | yap.exe record-replay --size <W>x<H> --fps <N> [--clicks <recording.json>]");
        return 2;
    };
    let clicks = clicks_from.map(|p| clicks_of(&p, w, h)).unwrap_or_default();
    let mut stdin = std::io::stdin().lock();
    let out = replay(|buf| stdin.read_exact(buf).is_ok(), w, h, fps.max(1), &clicks);
    println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
    0
}

/// A recording's clicks (`.json`'s `clicks`, in its frames' pixels) at
/// `w` × `h`: (moment, x, y).
fn clicks_of(path: &str, w: usize, h: usize) -> Vec<(u64, i32, i32)> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return Vec::new() };
    let (fw, fh) = (v["width"].as_f64().unwrap_or(w as f64).max(1.0), v["height"].as_f64().unwrap_or(h as f64).max(1.0));
    v["clicks"]
        .as_array()
        .map(|cs| {
            cs.iter()
                .filter_map(|c| Some((c["tMs"].as_u64()?, (c["x"].as_f64()? * w as f64 / fw) as i32, (c["y"].as_f64()? * h as f64 / fh) as i32)))
                .collect()
        })
        .unwrap_or_default()
}

/// The frames kept from pictures `next` fills in turn (`false`: no more),
/// `w` × `h` BGRA at `fps`, with `clicks` clicked. Pure but for `next`.
pub fn replay(mut next: impl FnMut(&mut [u8]) -> bool, w: usize, h: usize, fps: u64, clicks: &[(u64, i32, i32)]) -> serde_json::Value {
    let mut buf = vec![0u8; w * h * 4];
    let mut sampler = Sampler::default();
    let mut collector = Collector::default();
    let mut marks: Vec<&'static str> = Vec::new();
    let mut burst_until = 0u64;
    let mut clicked = 0usize;
    let (mut frames, mut looks) = (0u64, 0u64);
    while next(&mut buf) {
        let t = frames * 1000 / fps;
        frames += 1;
        while clicked < clicks.len() && clicks[clicked].0 <= t {
            let (at, x, y) = clicks[clicked];
            burst_until = burst_until.max(sampler.click(at, (x, y)));
            clicked += 1;
        }
        let burst = t < burst_until;
        let Some((t_ms, click)) = sampler.look(t, burst, Some(t)) else { continue };
        looks += 1;
        let taken = collector.offer(&buf, w, h, t_ms, None, click.is_some());
        if taken.changed {
            burst_until = burst_until.max(t_ms + BURST_FOR_MS);
        }
        if !taken.keep {
            continue;
        }
        if let Some(i) = taken.drop {
            marks.remove(i);
        }
        let is_click = click.is_some();
        marks.push(if is_click && !taken.changed { "click" } else if burst { "burst" } else if is_click { "click" } else { "" });
    }
    let kept: Vec<serde_json::Value> = collector.kept.iter().zip(&marks).map(|(k, m)| serde_json::json!({ "tMs": k.t_ms, "mark": m })).collect();
    serde_json::json!({ "frames": frames, "looks": looks, "kept": kept })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page each `page_ms`: a band whose width says which.
    fn page(p: usize, w: usize, h: usize) -> Vec<u8> {
        let mut out = vec![30u8; w * h * 4];
        for y in 0..h {
            for x in 0..(p % 6 + 1) * w / 7 {
                out[(y * w + x) * 4..(y * w + x) * 4 + 3].copy_from_slice(&[220, 220, 220]);
            }
        }
        out
    }

    #[test]
    fn every_screen_up_half_a_second_or_more_gets_a_frame() {
        // 20 s at 30 fps; a new page at these moments, each shown 0.6–2 s.
        let changes = [0u64, 2_000, 2_700, 4_000, 4_600, 6_500, 7_200, 9_000, 9_600, 11_000, 12_400, 13_000, 15_000, 15_700, 18_000];
        let (w, h) = (112, 63);
        let mut i = 0u64;
        let out = replay(
            |buf| {
                if i >= 600 {
                    return false;
                }
                let t = i * 1000 / 30;
                let p = changes.iter().rposition(|&c| c <= t).unwrap_or(0);
                buf.copy_from_slice(&page(p, w, h));
                i += 1;
                true
            },
            w,
            h,
            30,
            &[(2_600, 10, 10), (9_500, 10, 10)],
        );
        let kept: Vec<u64> = out["kept"].as_array().unwrap().iter().map(|k| k["tMs"].as_u64().unwrap()).collect();
        for (n, &c) in changes.iter().enumerate() {
            let end = changes.get(n + 1).copied().unwrap_or(20_000);
            assert!(kept.iter().any(|&k| k >= c && k < end), "the page from {c} ms has no frame: {kept:?}");
        }
    }
}
