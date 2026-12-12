//! `yap.exe record-dump --out <folder> [--seconds N] [--monitor] [--tone]` (debug
//! builds): the recorder checked on this PC without recording anything of
//! yours. A test window of its own (a page that turns every 0.7 s, with a
//! counter) is recorded — as a window, or with `--monitor` as a box on its
//! monitor — into `<folder>/recording.mp4`, with the frames a model would
//! see as PNGs beside it, and a JSON summary printed. `--tone`: the video's
//! sound path too, a 440 Hz tone that starts 0.5 s in, in 0.1 s pieces as a
//! microphone's come (no microphone opened). Nothing of Yap starts.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::capture::{self, Target};
use super::frames;

/// How long a page stays in the test window.
#[cfg(windows)]
const PAGE_MS: u32 = 700;

pub fn main(args: Vec<String>) -> i32 {
    let mut out: Option<PathBuf> = None;
    let mut seconds = 4u64;
    let mut monitor = false;
    let mut tone = false;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out = it.next().map(PathBuf::from),
            "--seconds" => seconds = it.next().and_then(|s| s.parse().ok()).unwrap_or(4),
            "--monitor" => monitor = true,
            "--tone" => tone = true,
            _ => {}
        }
    }
    let Some(out) = out else {
        eprintln!("usage: yap.exe record-dump --out <folder> [--seconds N] [--monitor] [--tone]");
        return 2;
    };
    match run(&out, seconds, monitor, tone) {
        Ok(v) => {
            println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
            0
        }
        Err(e) => {
            eprintln!("record-dump: {e}");
            1
        }
    }
}

#[cfg(windows)]
fn run(out: &std::path::Path, seconds: u64, monitor: bool, tone: bool) -> Result<serde_json::Value, String> {
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let (hwnd, rect, close) = window::show();
    let target = if monitor {
        let monitors = crate::snip::capture::monitors();
        let m = monitors
            .iter()
            .find(|m| rect.0 >= m.x && rect.1 >= m.y && rect.0 < m.x + m.width as i32 && rect.1 < m.y + m.height as i32)
            .ok_or("the test window isn't on a monitor")?;
        Target::Monitor {
            handle: m.handle,
            origin_x: m.x,
            origin_y: m.y,
            x: (rect.0 - m.x) as u32,
            y: (rect.1 - m.y) as u32,
            width: rect.2 as u32,
            height: rect.3 as u32,
            hdr: m.hdr,
            white_nits: m.white_nits,
        }
    } else {
        let hdr = crate::snip::capture::monitors().iter().find(|m| rect.0 >= m.x && rect.0 < m.x + m.width as i32).map(|m| (m.hdr, m.white_nits));
        let (hdr, white_nits) = hdr.unwrap_or((false, 80.0));
        Target::Window { hwnd, hdr, white_nits }
    };
    let video = out.join("recording.mp4");
    let (tx, rx) = mpsc::channel();
    let t = Instant::now();
    let (sound_in, sound_out) = super::encode::sound();
    let running = capture::start(target, video.clone(), Duration::from_secs(seconds + 30), tx, std::sync::Arc::new(capture::Pace::default()), tone.then_some(sound_out));
    let start_ms = t.elapsed().as_millis() as u64;
    let tone_stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let tone_thread = tone.then(|| {
        let stop = std::sync::Arc::clone(&tone_stop);
        let t0 = Instant::now();
        std::thread::spawn(move || tone_feed(sound_in, t0, &stop))
    });
    let running = match running {
        Ok(r) => r,
        Err(e) => {
            close();
            return Err(e);
        }
    };
    std::thread::sleep(Duration::from_secs(seconds));
    tone_stop.store(true, std::sync::atomic::Ordering::SeqCst);
    let tone_sent = tone_thread.and_then(|t| t.join().ok()).unwrap_or(0);
    let t = Instant::now();
    let finished = running.stop();
    let stop_ms = t.elapsed().as_millis() as u64;
    close();
    let finished = finished?;
    // The frames a model would see.
    let mut keeper = frames::Keeper::default();
    let mut kept = Vec::new();
    let mut offered = 0;
    while let Ok(s) = rx.try_recv() {
        offered += 1;
        if !keeper.offer(&s.bgra, s.width as usize, s.height as usize) {
            continue;
        }
        let (kw, kh) = frames::kept_size(s.width, s.height);
        let rgba = frames::to_rgba(frames::shrink(&s.bgra, s.width, s.height, kw, kh));
        let name = frames::file_name(kept.len() + 1, s.t_ms);
        let png = crate::snip::images::encode_png(&rgba, kw, kh, true)?;
        std::fs::write(out.join(&name), png).map_err(|e| e.to_string())?;
        kept.push(frames::Kept { t_ms: s.t_ms, file: name, width: kw, height: kh, ..Default::default() });
    }
    let bytes = std::fs::metadata(&finished.video).map(|m| m.len()).unwrap_or(0);
    Ok(serde_json::json!({
        "video": finished.video,
        "bytes": bytes,
        "size": [finished.width, finished.height],
        "durationMs": finished.duration_ms,
        "framesSeen": finished.frames_seen,
        "framesWritten": finished.frames_written,
        "startMs": start_ms,
        "stopMs": stop_ms,
        "samplesOffered": offered,
        "framesKept": kept.iter().map(|k| format!("{}  {}", frames::stamp(k.t_ms), k.file)).collect::<Vec<_>>(),
        "pages": seconds * 1000 / u64::from(PAGE_MS),
        "toneSamples": tone_sent,
    }))
}

/// `--tone`: 440 Hz from 0.5 s in, a piece each 100 ms, kept to the clock as
/// the microphone's sound is (`encode::lead_in`); the samples sent.
#[cfg(windows)]
fn tone_feed(mut sound: super::encode::SoundIn, t0: Instant, stop: &std::sync::atomic::AtomicBool) -> usize {
    use super::encode::{lead_in, to_i16, SOUND_RATE};
    let rate = SOUND_RATE as usize;
    std::thread::sleep(Duration::from_millis(500));
    let mut made = 0usize;
    while !stop.load(std::sync::atomic::Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(100));
        let piece: Vec<f32> = (0..rate / 10).map(|i| 0.3 * (std::f32::consts::TAU * 440.0 * (made + i) as f32 / rate as f32).sin()).collect();
        made += piece.len();
        let elapsed = t0.elapsed().as_millis() as usize * rate / 1000;
        let quiet = lead_in(sound.sent(), piece.len(), elapsed);
        let mut out = vec![0i16; quiet];
        out.extend(to_i16(&piece));
        sound.send(out);
    }
    sound.sent()
}

#[cfg(not(windows))]
fn run(_out: &std::path::Path, _seconds: u64, _monitor: bool, _tone: bool) -> Result<serde_json::Value, String> {
    Err("Windows only".into())
}

/// A test window: a page (a coloured band and a big number) that turns
/// every [`PAGE_MS`], never focused, until the returned closer runs.
#[cfg(windows)]
mod window {
    use super::PAGE_MS;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc;
    use windows::core::w;
    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, InvalidateRect, SetBkMode, SetTextColor, DT_CENTER, DT_SINGLELINE,
        DT_VCENTER, PAINTSTRUCT, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::*;

    static PAGE: AtomicU32 = AtomicU32::new(0);
    const W: i32 = 640;
    const H: i32 = 360;

    unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_TIMER => {
                PAGE.fetch_add(1, Ordering::SeqCst);
                let _ = InvalidateRect(Some(hwnd), None, true);
                LRESULT(0)
            }
            WM_PAINT => {
                let page = PAGE.load(Ordering::SeqCst);
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                let bg = CreateSolidBrush(COLORREF(0x00202020));
                FillRect(dc, &RECT { left: 0, top: 0, right: W, bottom: H }, bg);
                let _ = DeleteObject(bg.into());
                let colours = [0x0000c0ffu32, 0x00ffa000, 0x0030c040, 0x00c040c0];
                let band = CreateSolidBrush(COLORREF(colours[page as usize % colours.len()]));
                let x = (page as i32 % 8) * (W / 8);
                FillRect(dc, &RECT { left: x, top: 0, right: x + W / 8, bottom: H }, band);
                let _ = DeleteObject(band.into());
                SetBkMode(dc, TRANSPARENT);
                SetTextColor(dc, COLORREF(0x00f5f5f5));
                let mut text: Vec<u16> = format!("Page {}", page + 1).encode_utf16().collect();
                let mut rc = RECT { left: 0, top: 0, right: W, bottom: H };
                DrawTextW(dc, &mut text, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    /// The window's handle, its rect (x, y, w, h) and its closer.
    type Shown = (isize, (i32, i32, i32, i32), Box<dyn FnOnce()>);

    /// The test window up: see [`Shown`].
    pub fn show() -> Shown {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            let inst = HINSTANCE(GetModuleHandleW(None).map(|m| m.0).unwrap_or_default());
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(proc_),
                hInstance: inst,
                lpszClassName: w!("YapRecordTest"),
                ..Default::default()
            };
            RegisterClassExW(&class);
            let (x, y) = (120, 120);
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("YapRecordTest"),
                w!("Yap recording test"),
                WS_POPUP,
                x,
                y,
                W,
                H,
                None,
                None,
                Some(inst),
                None,
            )
            .unwrap_or_default();
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = windows::Win32::Graphics::Gdi::UpdateWindow(hwnd);
            SetTimer(Some(hwnd), 1, PAGE_MS, None);
            let _ = tx.send((GetCurrentThreadId(), hwnd.0 as isize, (x, y, W, H)));
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = DestroyWindow(hwnd);
        });
        let (thread, hwnd, rect) = rx.recv().unwrap_or((0, 0, (0, 0, 0, 0)));
        std::thread::sleep(std::time::Duration::from_millis(300));
        let close = Box::new(move || unsafe {
            let _ = PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0));
        });
        (hwnd, rect, close)
    }
}
