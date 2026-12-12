//! **Recording the screen** on the GPU (Windows only): Windows.Graphics.
//! Capture's frames of a monitor (cut to the box chosen) or of a window,
//! drawn into the video's own frames and handed to the encoder
//! ([`super::encode`]), and a picture read back every
//! [`frames::SAMPLE_MS`] for the frames a model sees.
//!
//! - **One pass a frame**, a pixel shader: the box cut from the monitor's
//!   frame is drawn into a fresh BGRA texture the video's size (at most
//!   [`MAX_EDGE`] on its long side, even), sampled smoothly. On a monitor
//!   with **HDR** on the frame is FP16 (scRGB, linear) and the shader
//!   divides Windows' SDR boost out and applies the sRGB curve: the same
//!   sums as Snip's `snip/hdr.rs`, so a recording isn't washed out where a
//!   screenshot isn't.
//! - **The pace**: Windows hands a frame only when the picture changes, at
//!   most the monitor's refresh; [`super::encode::FPS`] at most go on, the
//!   rest are skipped. A still screen sends nothing: the last frame is
//!   repeated at the stop, so the video lasts as long as the recording.
//! - **The frames a model sees**: the latest video frame read back every
//!   [`frames::SAMPLE_MS`] — a change that came between two looks is read
//!   at the next one, even if nothing moves after it.
//! - **The cursor** is in the recording (where you clicked shows); the
//!   yellow capture border is off where Windows allows it (Yap draws its
//!   own, kept out of the capture: `computer/indicator.rs`'s).
//!
//! The capture pattern is Snip's own (`snip/capture.rs`: robmikh's and
//! windows-capture's, MIT), kept running.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use super::frames;

/// The video's longest side, at most (a 2560 × 1440 screen records at
/// 1920 × 1080: text stays readable, the file a third the size).
pub const MAX_EDGE: u32 = 1920;

/// What's recorded.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// A box on one monitor, in that monitor's own physical pixels (the
    /// monitor's top-left on the virtual desktop: `origin_x`, `origin_y`).
    Monitor { handle: isize, origin_x: i32, origin_y: i32, x: u32, y: u32, width: u32, height: u32, hdr: bool, white_nits: f32 },
    /// A window, wherever it goes (its own pixels only: nothing over it):
    /// what Claude's own recording takes (`record-dump` checks it now).
    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    Window { hwnd: isize, hdr: bool, white_nits: f32 },
}

/// A picture read back for the frames a model sees: BGRA, tightly packed.
pub struct Sample {
    pub t_ms: u64,
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
    /// Where the pointer was, in the frame's pixels (off it: `None`).
    pub cursor: Option<(u32, u32)>,
    /// Looked at in a burst ([`Pace`]): the picture was changing.
    pub burst: bool,
    /// Looked at just after a click there (the frame's pixels).
    pub click: Option<(u32, u32)>,
}

/// **What the frames' pace follows**, shared with their keeper
/// (`recording.rs`): after the picture changed, a look every
/// [`frames::BURST_MS`] until `burst_until_ms` (the capture's clock), so a
/// quick animation isn't missed between two half-second looks.
#[derive(Debug, Default)]
pub struct Pace {
    pub burst_until_ms: std::sync::atomic::AtomicU64,
}

/// A point on the virtual desktop in the frame's pixels (the video's size
/// `vw` × `vh`), if it's in what's recorded: a monitor's box, or a window
/// at `window` (its place and size on the desktop now, physical: `(x, y, w,
/// h)`; its picture fitted into the frame and centred, as it's drawn). Pure.
pub fn to_frame(target: &Target, (sx, sy): (i32, i32), vw: u32, vh: u32, window: Option<(i32, i32, u32, u32)>) -> Option<(u32, u32)> {
    let (lx, ly, width, height, (fx, fy, fw, fh)) = match target {
        Target::Monitor { origin_x, origin_y, x, y, width, height, .. } => (sx - origin_x - *x as i32, sy - origin_y - *y as i32, *width, *height, (0.0, 0.0, vw as f32, vh as f32)),
        Target::Window { .. } => {
            let (wx, wy, ww, wh) = window?;
            (sx - wx, sy - wy, ww, wh, fitted(ww, wh, vw, vh))
        }
    };
    if lx < 0 || ly < 0 || lx >= width as i32 || ly >= height as i32 || width == 0 || height == 0 {
        return None;
    }
    let x = fx + lx as f32 * fw / width as f32;
    let y = fy + ly as f32 * fh / height as f32;
    Some(((x.round() as u32).min(vw.saturating_sub(1)), (y.round() as u32).min(vh.saturating_sub(1))))
}

/// A window's place and size on the desktop now (physical: its visible
/// frame, `DWMWA_EXTENDED_FRAME_BOUNDS`, as a window recording's picture
/// is), as [`to_frame`] takes it; a test run's stand-in desktop's when it
/// has one.
pub fn window_place(target: &Target) -> Option<(i32, i32, u32, u32)> {
    let Target::Window { hwnd, .. } = target else { return None };
    let desk = crate::computer::shot::desk().ok()?;
    let w = desk.windows().into_iter().find(|w| w.hwnd == *hwnd)?;
    Some((w.rect.x, w.rect.y, w.rect.w.max(0) as u32, w.rect.h.max(0) as u32))
}

/// How a recording ended.
#[derive(Debug, Clone)]
pub struct Finished {
    pub video: PathBuf,
    pub width: u32,
    pub height: u32,
    pub duration_ms: u64,
    /// Frames Windows handed, and the ones that went into the video.
    pub frames_seen: u64,
    pub frames_written: u64,
}

/// The video's size for a `w` × `h` source: at most [`MAX_EDGE`] on its
/// long side, even. Pure.
pub fn video_size(w: u32, h: u32) -> (u32, u32) {
    let long = w.max(h).max(1);
    let s = if long > MAX_EDGE { f64::from(MAX_EDGE) / f64::from(long) } else { 1.0 };
    let w = ((f64::from(w) * s).round() as u32).max(2);
    let h = ((f64::from(h) * s).round() as u32).max(2);
    (super::encode::even(w), super::encode::even(h))
}

/// Where a `cw` × `ch` picture sits in a `vw` × `vh` frame, its shape kept
/// and centred: `(x, y, w, h)`. Pure.
pub fn fitted(cw: u32, ch: u32, vw: u32, vh: u32) -> (f32, f32, f32, f32) {
    if cw == 0 || ch == 0 {
        return (0.0, 0.0, vw as f32, vh as f32);
    }
    let s = (vw as f32 / cw as f32).min(vh as f32 / ch as f32);
    let (w, h) = (cw as f32 * s, ch as f32 * s);
    ((vw as f32 - w) / 2.0, (vh as f32 - h) / 2.0, w, h)
}

/// A recording under way: [`stop`](Running::stop) ends it.
pub struct Running {
    stop: Arc<AtomicBool>,
    done: Option<std::thread::JoinHandle<Result<Finished, String>>>,
}

impl Running {
    /// Has it ended by itself (the window closed, an error, the limit)?
    pub fn ended(&self) -> bool {
        self.done.as_ref().is_none_or(|d| d.is_finished())
    }

    /// Stop, and wait for the file.
    pub fn stop(mut self) -> Result<Finished, String> {
        self.stop.store(true, Ordering::SeqCst);
        match self.done.take().map(|d| d.join()) {
            Some(Ok(r)) => r,
            _ => Err("the recording stopped unexpectedly".into()),
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// Start recording `target` into `video` for at most `limit`; every
/// [`frames::SAMPLE_MS`] a picture goes to `samples`; with `sound`, the
/// video has it too (`encode.rs`). Returns once the capture has started (or
/// couldn't).
#[cfg(windows)]
pub fn start(target: Target, video: PathBuf, limit: Duration, samples: mpsc::Sender<Sample>, pace: Arc<Pace>, sound: Option<super::encode::SoundOut>) -> Result<Running, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let flag = Arc::clone(&stop);
    let done = std::thread::Builder::new()
        .name("record-capture".into())
        .spawn(move || win::run(target, video, limit, samples, flag, ready_tx, pace, sound))
        .map_err(|e| e.to_string())?;
    match ready_rx.recv_timeout(Duration::from_secs(10)) {
        Ok(Ok(())) => Ok(Running { stop, done: Some(done) }),
        Ok(Err(e)) => {
            let _ = done.join();
            Err(e)
        }
        Err(_) => Err("the screen capture didn't start".into()),
    }
}

#[cfg(not(windows))]
pub fn start(_target: Target, _video: PathBuf, _limit: Duration, _samples: mpsc::Sender<Sample>, _pace: Arc<Pace>, _sound: Option<super::encode::SoundOut>) -> Result<Running, String> {
    Err("Recording the screen needs Windows for now".into())
}

/// **A stand-in recording** (a test run, never the real screen): pictures
/// made up every [`frames::SAMPLE_MS`] — a page number that turns each
/// `page_ms` — sent to `samples` until stopped; the video is `fixture`'s
/// bytes (a tiny MP4) written at the stop.
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub fn start_fake(video: PathBuf, fixture: &'static [u8], page_ms: u64, samples: mpsc::Sender<Sample>) -> Running {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let done = std::thread::Builder::new()
        .name("record-fake".into())
        .spawn(move || {
            let started = Instant::now();
            let (w, h) = (320u32, 180u32);
            let mut t = 0u64;
            let mut last_click = crate::recording::clicks::latest().map(|c| c.0);
            while !flag.load(Ordering::SeqCst) {
                let page = (t / page_ms.max(1)) as u8;
                let mut bgra = vec![0u8; (w * h * 4) as usize];
                for (i, px) in bgra.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let x = (i as u32) % w;
                    // A band whose width says the page: each page a
                    // different picture.
                    let lit = x < u32::from(page % 8 + 1) * 40;
                    let v = if lit { 220 } else { 30 };
                    px.copy_from_slice(&[v, v, v, 255]);
                }
                // A click staged since (e2e_recording_click): the same page, looked at again with it.
                let click = crate::recording::clicks::latest().filter(|c| Some(c.0) != last_click);
                let _ = samples.send(Sample { t_ms: t, width: w, height: h, bgra: bgra.clone(), cursor: None, burst: false, click: None });
                if let Some(c) = click {
                    last_click = Some(c.0);
                    let at = ((c.1.max(0) as u32).min(w - 1), (c.2.max(0) as u32).min(h - 1));
                    let _ = samples.send(Sample { t_ms: t + 1, width: w, height: h, bgra, cursor: Some(at), burst: false, click: Some(at) });
                }
                std::thread::sleep(Duration::from_millis(frames::SAMPLE_MS));
                t = started.elapsed().as_millis() as u64;
            }
            std::fs::write(&video, fixture).map_err(|e| e.to_string())?;
            Ok(Finished { video, width: w, height: h, duration_ms: started.elapsed().as_millis() as u64, frames_seen: 0, frames_written: 0 })
        })
        .ok();
    Running { stop, done }
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::core::{s, IInspectable, Interface};
    use windows::Foundation::TypedEventHandler;
    use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem};
    use windows::Graphics::DirectX::Direct3D11::{IDirect3DDevice, IDirect3DSurface};
    use windows::Graphics::DirectX::DirectXPixelFormat;
    use windows::Win32::Foundation::{HMODULE, HWND};
    use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
    use windows::Win32::Graphics::Direct3D::{ID3DBlob, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST};
    use windows::Win32::Graphics::Direct3D11::*;
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_SAMPLE_DESC};
    use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};
    use windows::Win32::Graphics::Gdi::HMONITOR;
    use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, CreateDirect3D11SurfaceFromDXGISurface, IDirect3DDxgiInterfaceAccess};
    use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

    /// The pass: a triangle over the whole frame, the source sampled; on an
    /// HDR monitor Windows' boost divided out and the sRGB curve applied
    /// (`snip/hdr.rs`'s sums).
    const SHADER: &str = r#"
Texture2D<float4> src : register(t0);
SamplerState smp : register(s0);
cbuffer Params : register(b0) { float scale; float hdr; float2 pad; };
struct V { float4 pos : SV_Position; float2 uv : TEXCOORD0; };
V vs(uint id : SV_VertexID) {
    V o;
    o.uv = float2((id << 1) & 2, id & 2);
    o.pos = float4(o.uv * float2(2, -2) + float2(-1, 1), 0, 1);
    return o;
}
float enc(float x) { return x <= 0.0031308 ? 12.92 * x : 1.055 * pow(x, 1.0 / 2.4) - 0.055; }
float4 ps(V i) : SV_Target {
    float4 c = src.Sample(smp, i.uv);
    if (hdr > 0.5) {
        float3 l = saturate(max(c.rgb, 0) * scale);
        return float4(enc(l.r), enc(l.g), enc(l.b), 1);
    }
    return float4(c.rgb, 1);
}
"#;

    fn err(what: &str) -> windows::core::Error {
        windows::core::Error::new(windows::Win32::Foundation::E_FAIL, what)
    }

    fn compile(entry: windows::core::PCSTR, target: windows::core::PCSTR) -> windows::core::Result<Vec<u8>> {
        let mut code: Option<ID3DBlob> = None;
        let mut errors: Option<ID3DBlob> = None;
        let r = unsafe { D3DCompile(SHADER.as_ptr() as *const _, SHADER.len(), s!("record"), None, None, entry, target, 0, 0, &mut code, Some(&mut errors)) };
        if let Err(e) = r {
            let msg = errors
                .map(|b| unsafe { String::from_utf8_lossy(std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize())).into_owned() })
                .unwrap_or_default();
            return Err(windows::core::Error::new(e.code(), msg.trim()));
        }
        let b = code.ok_or_else(|| err("no shader"))?;
        Ok(unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()) }.to_vec())
    }

    struct Gpu {
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        winrt: IDirect3DDevice,
        vs: ID3D11VertexShader,
        ps: ID3D11PixelShader,
        sampler: ID3D11SamplerState,
        params: ID3D11Buffer,
    }

    fn gpu(hdr: bool, white_nits: f32) -> windows::core::Result<Gpu> {
        let mut device = None;
        let mut context = None;
        let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
        let mut made = unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), flags, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)) };
        if made.is_err() {
            made = unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)) };
        }
        made?;
        let device = device.ok_or_else(|| err("no Direct3D device"))?;
        let context = context.ok_or_else(|| err("no Direct3D context"))?;
        // The encoder uses the frames from its own threads.
        if let Ok(mt) = device.cast::<ID3D11Multithread>() {
            unsafe {
                let _ = mt.SetMultithreadProtected(true);
            }
        }
        let dxgi: IDXGIDevice = device.cast()?;
        let winrt: IDirect3DDevice = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi)? }.cast()?;
        let vs_code = compile(s!("vs"), s!("vs_4_0"))?;
        let ps_code = compile(s!("ps"), s!("ps_4_0"))?;
        let mut vs = None;
        let mut ps = None;
        unsafe {
            device.CreateVertexShader(&vs_code, None, Some(&mut vs))?;
            device.CreatePixelShader(&ps_code, None, Some(&mut ps))?;
        }
        let sampler_desc = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            ComparisonFunc: D3D11_COMPARISON_NEVER,
            MaxLOD: f32::MAX,
            ..Default::default()
        };
        let mut sampler = None;
        unsafe { device.CreateSamplerState(&sampler_desc, Some(&mut sampler))? };
        // scale = 80 / the SDR white level (scRGB 1.0 is 80 nits).
        let scale = if hdr && white_nits > 0.0 { crate::snip::hdr::SCRGB_WHITE_NITS / white_nits } else { 1.0 };
        let consts: [f32; 4] = [scale, if hdr { 1.0 } else { 0.0 }, 0.0, 0.0];
        let buf_desc = D3D11_BUFFER_DESC { ByteWidth: 16, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
        let init = D3D11_SUBRESOURCE_DATA { pSysMem: consts.as_ptr() as *const _, ..Default::default() };
        let mut params = None;
        unsafe { device.CreateBuffer(&buf_desc, Some(&init), Some(&mut params))? };
        Ok(Gpu {
            device,
            context,
            winrt,
            vs: vs.ok_or_else(|| err("no vertex shader"))?,
            ps: ps.ok_or_else(|| err("no pixel shader"))?,
            sampler: sampler.ok_or_else(|| err("no sampler"))?,
            params: params.ok_or_else(|| err("no constants"))?,
        })
    }

    fn texture(gpu: &Gpu, w: u32, h: u32, format: DXGI_FORMAT, bind: u32, staging: bool) -> windows::core::Result<ID3D11Texture2D> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: if staging { D3D11_USAGE_STAGING } else { D3D11_USAGE_DEFAULT },
            BindFlags: bind,
            CPUAccessFlags: if staging { D3D11_CPU_ACCESS_READ.0 as u32 } else { 0 },
            MiscFlags: 0,
        };
        let mut t = None;
        unsafe { gpu.device.CreateTexture2D(&desc, None, Some(&mut t))? };
        t.ok_or_else(|| err("no texture"))
    }

    /// The box cut from the frame, kept (the shader reads it).
    struct Input {
        tex: ID3D11Texture2D,
        srv: ID3D11ShaderResourceView,
        w: u32,
        h: u32,
        format: DXGI_FORMAT,
    }

    fn input(gpu: &Gpu, w: u32, h: u32, format: DXGI_FORMAT) -> windows::core::Result<Input> {
        let tex = texture(gpu, w, h, format, D3D11_BIND_SHADER_RESOURCE.0 as u32, false)?;
        let mut srv = None;
        unsafe { gpu.device.CreateShaderResourceView(&tex, None, Some(&mut srv))? };
        Ok(Input { tex, srv: srv.ok_or_else(|| err("no view"))?, w, h, format })
    }

    /// One video frame: the box drawn into a fresh texture the video's size.
    fn draw(gpu: &Gpu, input: &Input, vw: u32, vh: u32, place: (f32, f32, f32, f32)) -> windows::core::Result<ID3D11Texture2D> {
        let out = texture(gpu, vw, vh, DXGI_FORMAT_B8G8R8A8_UNORM, (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, false)?;
        let mut rtv = None;
        unsafe {
            gpu.device.CreateRenderTargetView(&out, None, Some(&mut rtv))?;
            let rtv = rtv.ok_or_else(|| err("no target"))?;
            let c = &gpu.context;
            c.ClearRenderTargetView(&rtv, &[0.0, 0.0, 0.0, 1.0]);
            c.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: place.0, TopLeftY: place.1, Width: place.2, Height: place.3, MinDepth: 0.0, MaxDepth: 1.0 }]));
            c.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.IASetInputLayout(None);
            c.VSSetShader(&gpu.vs, None);
            c.PSSetShader(&gpu.ps, None);
            c.PSSetShaderResources(0, Some(&[Some(input.srv.clone())]));
            c.PSSetSamplers(0, Some(&[Some(gpu.sampler.clone())]));
            c.PSSetConstantBuffers(0, Some(&[Some(gpu.params.clone())]));
            c.Draw(3, 0);
            c.PSSetShaderResources(0, Some(&[None]));
            c.OMSetRenderTargets(None, None);
            c.Flush();
        }
        Ok(out)
    }

    fn surface(out: &ID3D11Texture2D) -> windows::core::Result<IDirect3DSurface> {
        let dxgi: IDXGISurface = out.cast()?;
        unsafe { CreateDirect3D11SurfaceFromDXGISurface(&dxgi)? }.cast()
    }

    /// A video frame read back: BGRA, the pitch stripped.
    fn read_back(gpu: &Gpu, out: &ID3D11Texture2D, staging: &ID3D11Texture2D, w: u32, h: u32) -> windows::core::Result<Vec<u8>> {
        unsafe {
            gpu.context.CopyResource(staging, out);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            gpu.context.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let (w, h, pitch) = (w as usize, h as usize, mapped.RowPitch as usize);
            let bytes = std::slice::from_raw_parts(mapped.pData as *const u8, pitch * h);
            let mut px = vec![0u8; w * h * 4];
            for (row, dst) in px.chunks_exact_mut(w * 4).enumerate() {
                dst.copy_from_slice(&bytes[row * pitch..row * pitch + w * 4]);
            }
            gpu.context.Unmap(staging, 0);
            Ok(px)
        }
    }

    fn item_for(target: &Target) -> windows::core::Result<GraphicsCaptureItem> {
        let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        unsafe {
            match target {
                Target::Monitor { handle, .. } => interop.CreateForMonitor(HMONITOR(*handle as *mut _)),
                Target::Window { hwnd, .. } => interop.CreateForWindow(HWND(*hwnd as *mut _)),
            }
        }
    }

    /// Where the pointer is, on the virtual desktop.
    fn cursor_now() -> Option<(i32, i32)> {
        let mut p = windows::Win32::Foundation::POINT::default();
        unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) }.ok().map(|_| (p.x, p.y))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn run(
        target: Target,
        video: PathBuf,
        limit: Duration,
        samples: mpsc::Sender<Sample>,
        stop: Arc<AtomicBool>,
        ready: mpsc::Sender<Result<(), String>>,
        pace: Arc<Pace>,
        sound: Option<super::super::encode::SoundOut>,
    ) -> Result<Finished, String> {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let (hdr, white) = match &target {
            Target::Monitor { hdr, white_nits, .. } | Target::Window { hdr, white_nits, .. } => (*hdr, *white_nits),
        };
        let set_up = (|| -> windows::core::Result<_> {
            let gpu = gpu(hdr, white)?;
            let item = item_for(&target)?;
            let size = item.Size()?;
            let format = if hdr { DirectXPixelFormat::R16G16B16A16Float } else { DirectXPixelFormat::B8G8R8A8UIntNormalized };
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&gpu.winrt, format, 2, size)?;
            let session = pool.CreateCaptureSession(&item)?;
            let _ = session.SetIsCursorCaptureEnabled(true);
            if crate::snip::capture::borderless() {
                let _ = session.SetIsBorderRequired(false);
            }
            Ok((gpu, item, pool, session, size, format))
        })();
        let (gpu, _item, pool, session, mut pool_size, format) = match set_up {
            Ok(s) => s,
            Err(e) => {
                let msg = format!("Yap couldn't capture the screen ({})", e.message());
                let _ = ready.send(Err(msg.clone()));
                return Err(msg);
            }
        };
        let dxgi_format = if hdr { DXGI_FORMAT_R16G16B16A16_FLOAT } else { DXGI_FORMAT_B8G8R8A8_UNORM };
        // The box (a monitor) or the whole window.
        let (crop_w, crop_h) = match &target {
            Target::Monitor { width, height, .. } => (*width, *height),
            Target::Window { .. } => (pool_size.Width.max(2) as u32, pool_size.Height.max(2) as u32),
        };
        let (vw, vh) = video_size(crop_w, crop_h);
        let with_sound = sound.is_some();
        let encoder = match super::super::encode::Encoder::start(&video, vw, vh, sound) {
            Ok(e) => e,
            Err(e) => {
                let _ = ready.send(Err(e.clone()));
                return Err(e);
            }
        };
        let staging = match texture(&gpu, vw, vh, DXGI_FORMAT_B8G8R8A8_UNORM, 0, true) {
            Ok(t) => t,
            Err(e) => {
                let msg = format!("Yap couldn't capture the screen ({})", e.message());
                let _ = ready.send(Err(msg.clone()));
                return Err(msg);
            }
        };
        let (tx, rx) = mpsc::channel::<()>();
        let arrived = pool.FrameArrived(&TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |_, _| {
            let _ = tx.send(());
            Ok(())
        }));
        if let Err(e) = arrived.and_then(|_| session.StartCapture()) {
            let msg = format!("Yap couldn't capture the screen ({})", e.message());
            let _ = ready.send(Err(msg.clone()));
            return Err(msg);
        }
        let _ = ready.send(Ok(()));
        tracing::info!(width = vw, height = vh, hdr, sound = with_sound, window = matches!(target, Target::Window { .. }), "recording: started");

        let started = Instant::now();
        let mut first: Option<i64> = None;
        let mut last_written: Option<i64> = None;
        let mut latest: Option<(ID3D11Texture2D, IDirect3DSurface, i64)> = None;
        // When to look (frames::Sampler); a click is looked at soon after it.
        let mut sampler = frames::Sampler::default();
        let mut last_click = crate::recording::clicks::latest().map(|c| c.0);
        let mut input_tex: Option<Input> = None;
        let mut seen = 0u64;
        let mut written = 0u64;
        let min_gap: i64 = 10_000_000 / i64::from(super::super::encode::FPS);
        let mut failure: Option<String> = None;
        loop {
            if stop.load(Ordering::SeqCst) || started.elapsed() >= limit {
                break;
            }
            let _ = rx.recv_timeout(Duration::from_millis(50));
            // The newest frame waiting (older ones are dropped).
            let mut frame: Option<Direct3D11CaptureFrame> = None;
            while let Ok(f) = pool.TryGetNextFrame() {
                frame = Some(f);
            }
            if let Some(frame) = frame {
                seen += 1;
                let t = frame.SystemRelativeTime().map(|t| t.Duration).unwrap_or(0);
                let base = *first.get_or_insert(t);
                let rel = (t - base).max(0);
                let due = last_written.is_none_or(|l| rel - l >= min_gap);
                if due {
                    let made = (|| -> windows::core::Result<(ID3D11Texture2D, IDirect3DSurface)> {
                        let content = frame.ContentSize()?;
                        // A window that changed size: the pool follows it.
                        if (content.Width != pool_size.Width || content.Height != pool_size.Height) && content.Width > 0 && content.Height > 0 {
                            pool.Recreate(&gpu.winrt, format, 2, content)?;
                            pool_size = content;
                        }
                        let access: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
                        let tex: ID3D11Texture2D = unsafe { access.GetInterface()? };
                        let mut desc = D3D11_TEXTURE2D_DESC::default();
                        unsafe { tex.GetDesc(&mut desc) };
                        let (sx, sy, sw, sh) = match &target {
                            Target::Monitor { x, y, width, height, .. } => {
                                let x = (*x).min(desc.Width.saturating_sub(2));
                                let y = (*y).min(desc.Height.saturating_sub(2));
                                (x, y, (*width).min(desc.Width - x), (*height).min(desc.Height - y))
                            }
                            Target::Window { .. } => {
                                let cw = (content.Width.max(2) as u32).min(desc.Width);
                                let ch = (content.Height.max(2) as u32).min(desc.Height);
                                (0, 0, cw, ch)
                            }
                        };
                        if input_tex.as_ref().is_none_or(|i| i.w != sw || i.h != sh || i.format != dxgi_format) {
                            input_tex = Some(input(&gpu, sw, sh, dxgi_format)?);
                        }
                        let inp = input_tex.as_ref().ok_or_else(|| err("no input"))?;
                        let bx = D3D11_BOX { left: sx, top: sy, front: 0, right: sx + sw, bottom: sy + sh, back: 1 };
                        unsafe { gpu.context.CopySubresourceRegion(&inp.tex, 0, 0, 0, 0, &tex, 0, Some(&bx)) };
                        let out = draw(&gpu, inp, vw, vh, fitted(sw, sh, vw, vh))?;
                        let surf = surface(&out)?;
                        Ok((out, surf))
                    })();
                    match made {
                        Ok((out, surf)) => {
                            if encoder.push(surf.clone(), rel) {
                                written += 1;
                            }
                            last_written = Some(rel);
                            latest = Some((out, surf, rel));
                        }
                        Err(e) => {
                            failure = Some(format!("a frame couldn't be drawn ({})", e.message()));
                            break;
                        }
                    }
                }
                drop(frame);
            }
            // The frames a model sees: the latest picture every half second
            // (every 100 ms in a burst, while it's changing or after a click)
            // if it's newer than the last one read, and soon after each click.
            let now_ms = started.elapsed().as_millis() as u64;
            if let Some(c) = crate::recording::clicks::latest().filter(|c| Some(c.0) != last_click) {
                last_click = Some(c.0);
                let at_ms = c.0.saturating_duration_since(started).as_millis() as u64;
                pace.burst_until_ms.fetch_max(sampler.click(at_ms, (c.1, c.2)), Ordering::Relaxed);
            }
            let burst = now_ms < pace.burst_until_ms.load(Ordering::Relaxed);
            let latest_ms = latest.as_ref().map(|(_, _, rel)| (*rel / 10_000) as u64);
            if let Some((t_ms, clicked)) = sampler.look(now_ms, burst, latest_ms) {
                if let Some((out, _, _)) = &latest {
                    if let Ok(bgra) = read_back(&gpu, out, &staging, vw, vh) {
                        let place = window_place(&target);
                        let cursor = cursor_now().and_then(|p| to_frame(&target, p, vw, vh, place));
                        let click = clicked.and_then(|p| to_frame(&target, p, vw, vh, place));
                        let _ = samples.send(Sample { t_ms, width: vw, height: vh, bgra, cursor, burst, click });
                    }
                }
            }
        }
        // The last picture, if a model hasn't seen it yet.
        if let Some((out, _, rel)) = &latest {
            if sampler.unseen((*rel / 10_000) as u64) {
                if let Ok(bgra) = read_back(&gpu, out, &staging, vw, vh) {
                    let cursor = cursor_now().and_then(|p| to_frame(&target, p, vw, vh, window_place(&target)));
                    let _ = samples.send(Sample { t_ms: (*rel / 10_000) as u64, width: vw, height: vh, bgra, cursor, burst: false, click: None });
                }
            }
        }
        let _ = session.Close();
        let _ = pool.Close();
        let end = first.map(|_| (started.elapsed().as_nanos() / 100) as i64);
        let duration_ms = end.map(|e| (e / 10_000) as u64).unwrap_or(0);
        // The last frame again at the stop: a still screen lasts.
        let last = match (&latest, end) {
            (Some((out, _, rel)), Some(e)) if e > *rel => surface(out).ok().map(|s| (s, e)),
            _ => None,
        };
        let finished = encoder.finish(last);
        tracing::info!(seen, written, duration_ms, failed = failure.is_some(), "recording: stopped");
        if let Some(f) = failure {
            return Err(f);
        }
        if written == 0 {
            return Err("Nothing was recorded: Windows sent no picture".into());
        }
        let video = finished?;
        Ok(Finished { video, width: vw, height: vh, duration_ms, frames_seen: seen, frames_written: written })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_big_screen_records_at_most_1920_wide_even_and_shaped() {
        assert_eq!(video_size(2560, 1440), (1920, 1080));
        assert_eq!(video_size(1280, 721), (1280, 720));
        assert_eq!(video_size(1440, 2560), (1080, 1920));
        assert_eq!(video_size(1, 1), (2, 2));
    }

    #[test]
    fn a_point_on_the_screen_lands_in_the_frame_scaled() {
        let t = Target::Monitor { handle: 1, origin_x: 2560, origin_y: 0, x: 100, y: 200, width: 1000, height: 500, hdr: false, white_nits: 80.0 };
        assert_eq!(to_frame(&t, (2660, 200), 500, 250, None), Some((0, 0)));
        assert_eq!(to_frame(&t, (3160, 450), 500, 250, None), Some((250, 125)));
        assert_eq!(to_frame(&t, (2659, 300), 500, 250, None), None, "left of the box");
        assert_eq!(to_frame(&t, (3660, 300), 500, 250, None), None, "right of it");
        // A window: where it is now, its picture fitted into the frame (700 × 500 into 320 × 180: 252 wide, centred).
        let w = Target::Window { hwnd: 1, hdr: false, white_nits: 80.0 };
        assert_eq!(to_frame(&w, (0, 0), 500, 250, None), None, "nowhere known");
        assert_eq!(to_frame(&w, (100, 80), 320, 180, Some((100, 80, 700, 500))), Some((34, 0)));
        assert_eq!(to_frame(&w, (300, 300), 320, 180, Some((100, 80, 700, 500))), Some((106, 79)));
        assert_eq!(to_frame(&w, (99, 300), 320, 180, Some((100, 80, 700, 500))), None, "left of the window");
        // The same size as the frame: one to one.
        assert_eq!(to_frame(&w, (1500, 300), 1578, 1108, Some((539, 156, 1578, 1108))), Some((961, 144)));
    }

    #[test]
    fn a_window_that_changed_shape_is_fitted_and_centred() {
        assert_eq!(fitted(1920, 1080, 1920, 1080), (0.0, 0.0, 1920.0, 1080.0));
        // Twice as wide as the video's shape: bars above and below.
        let (x, y, w, h) = fitted(2000, 500, 1000, 500);
        assert_eq!((x, w), (0.0, 1000.0));
        assert_eq!((y, h), (125.0, 250.0));
    }
}
