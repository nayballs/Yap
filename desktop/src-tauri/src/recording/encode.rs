//! **The video**: frames on the GPU into an H.264 MP4, with Windows' own
//! encoder (Windows only; nothing to download, no ffmpeg).
//!
//! A `MediaStreamSource` hands the frames, as Direct3D 11 surfaces, to a
//! `MediaTranscoder` writing an MP4 (H.264, no sound): the pattern Windows'
//! own media APIs give for it (`MediaStreamSample::CreateFromDirect3D11Surface`,
//! `PrepareMediaStreamSourceTranscodeAsync`), as screen recorders built on
//! Windows.Graphics.Capture use it. The transcoder asks for each sample
//! (`SampleRequested`) and the handler waits for the next frame; a `None`
//! ends the stream, and the file is finished when the transcode returns.
//! Hardware encoding where the graphics card has it, Windows' software
//! encoder where not.
//!
//! Sizes are even (H.264's 4:2:0 needs it): [`even`].

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Frames a second, at most.
pub const FPS: u32 = 30;

/// `n` rounded down to even, at least 2.
pub fn even(n: u32) -> u32 {
    (n & !1).max(2)
}

/// The bitrate for a `w` × `h` video: a fifth of a bit a pixel a frame, 3
/// to 20 Mbit/s — small text's one-pixel strokes kept (at a tenth they
/// blurred away in the video, 12 Dec 2026).
pub fn bitrate(w: u32, h: u32) -> u32 {
    let bits = f64::from(w) * f64::from(h) * f64::from(FPS) * 0.2;
    bits.clamp(3_000_000.0, 20_000_000.0) as u32
}

#[cfg(windows)]
pub use win::Encoder;

#[cfg(windows)]
mod win {
    use super::*;
    use windows::core::{HSTRING, PCWSTR};
    use windows::Foundation::{TimeSpan, TypedEventHandler};
    use windows::Graphics::DirectX::Direct3D11::IDirect3DSurface;
    use windows::Media::Core::{
        MediaStreamSample, MediaStreamSource, MediaStreamSourceSampleRequestedEventArgs, MediaStreamSourceStartingEventArgs,
        VideoStreamDescriptor,
    };
    use windows::Media::MediaProperties::{MediaEncodingProfile, MediaEncodingSubtypes, VideoEncodingProperties, VideoEncodingQuality};
    use windows::Media::Transcoding::MediaTranscoder;
    use windows::Storage::Streams::IRandomAccessStream;
    use windows::Win32::System::WinRT::CreateRandomAccessStreamOnFile;

    /// A frame on its way: its surface and when it was (100 ns units from
    /// the recording's start).
    struct Frame(IDirect3DSurface, i64);

    // SAFETY: a WinRT Direct3D surface (`CreateDirect3D11SurfaceFromDXGISurface`)
    // is agile, and the device under it is multithread-protected
    // (`capture.rs`): the transcoder's thread may hold it.
    unsafe impl Send for Frame {}

    /// `None` ends the video.
    type Sample = Option<Frame>;

    /// The video being written: [`push`](Encoder::push) frames,
    /// [`finish`](Encoder::finish) to close the file.
    pub struct Encoder {
        tx: mpsc::SyncSender<Sample>,
        done: Option<std::thread::JoinHandle<Result<(), String>>>,
        path: PathBuf,
    }

    impl Encoder {
        /// Start writing `path`, `w` × `h` (even), [`FPS`] at most.
        pub fn start(path: &Path, w: u32, h: u32) -> Result<Encoder, String> {
            let (w, h) = (even(w), even(h));
            // A few frames in flight, no more: a slow encoder drops frames
            // (`push`), never memory.
            let (tx, rx) = mpsc::sync_channel::<Sample>(6);
            let rx = Arc::new(Mutex::new(rx));
            let out = path.to_path_buf();
            let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
            let done = std::thread::Builder::new()
                .name("record-encode".into())
                .spawn(move || {
                    unsafe {
                        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
                    }
                    run(&out, w, h, rx, ready_tx)
                })
                .map_err(|e| e.to_string())?;
            match ready_rx.recv_timeout(Duration::from_secs(10)) {
                Ok(Ok(())) => Ok(Encoder { tx, done: Some(done), path: path.to_path_buf() }),
                Ok(Err(e)) => Err(e),
                Err(_) => Err("the video encoder didn't start".into()),
            }
        }

        /// A frame (100 ns units from the start). A full queue drops it:
        /// the encoder is behind, and the next frame is newer anyway.
        pub fn push(&self, surface: IDirect3DSurface, t: i64) -> bool {
            self.tx.try_send(Some(Frame(surface, t))).is_ok()
        }

        /// The last frame again at `t` (so the video lasts until the stop,
        /// a still screen included), then the end; waits for the file.
        pub fn finish(mut self, last: Option<(IDirect3DSurface, i64)>) -> Result<PathBuf, String> {
            if let Some((surface, t)) = last {
                let _ = self.tx.send(Some(Frame(surface, t)));
            }
            let _ = self.tx.send(None);
            match self.done.take().map(|d| d.join()) {
                Some(Ok(Ok(()))) => Ok(self.path.clone()),
                Some(Ok(Err(e))) => Err(e),
                _ => Err("the video encoder stopped".into()),
            }
        }
    }

    impl Drop for Encoder {
        fn drop(&mut self) {
            // Dropped without `finish` (a failure): end the stream so the
            // thread doesn't wait for ever.
            let _ = self.tx.try_send(None);
        }
    }

    fn run(path: &Path, w: u32, h: u32, rx: Arc<Mutex<mpsc::Receiver<Sample>>>, ready: mpsc::Sender<Result<(), String>>) -> Result<(), String> {
        let started = (|| -> windows::core::Result<_> {
            let props = VideoEncodingProperties::CreateUncompressed(&MediaEncodingSubtypes::Bgra8()?, w, h)?;
            let descriptor = VideoStreamDescriptor::Create(&props)?;
            let source = MediaStreamSource::CreateFromDescriptor(&descriptor)?;
            source.SetBufferTime(TimeSpan::default())?;
            source.Starting(&TypedEventHandler::<MediaStreamSource, MediaStreamSourceStartingEventArgs>::new(|_, args| {
                if let Some(a) = args.as_ref() {
                    a.Request()?.SetActualStartPosition(TimeSpan::default())?;
                }
                Ok(())
            }))?;
            let samples = Arc::clone(&rx);
            source.SampleRequested(&TypedEventHandler::<MediaStreamSource, MediaStreamSourceSampleRequestedEventArgs>::new(
                move |_, args| {
                    let Some(a) = args.as_ref() else { return Ok(()) };
                    let request = a.Request()?;
                    // Waits for the next frame (the transcoder pulls).
                    let next = samples.lock().ok().and_then(|r| r.recv().ok()).flatten();
                    match next {
                        Some(Frame(surface, t)) => {
                            let sample = MediaStreamSample::CreateFromDirect3D11Surface(&surface, TimeSpan { Duration: t })?;
                            request.SetSample(&sample)?;
                        }
                        None => request.SetSample(None::<&MediaStreamSample>)?,
                    }
                    Ok(())
                },
            ))?;

            let profile = MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD1080p)?;
            let video = profile.Video()?;
            video.SetWidth(w)?;
            video.SetHeight(h)?;
            video.SetBitrate(bitrate(w, h))?;
            let rate = video.FrameRate()?;
            rate.SetNumerator(FPS)?;
            rate.SetDenominator(1)?;
            profile.SetAudio(None::<&windows::Media::MediaProperties::AudioEncodingProperties>)?;

            // Opened read-write (FileAccessMode::ReadWrite, 1), which needs
            // the file there: made (emptied) first.
            std::fs::File::create(path).map_err(|e| windows::core::Error::new(windows::Win32::Foundation::E_FAIL, e.to_string()))?;
            let wide = HSTRING::from(path.as_os_str());
            let stream: IRandomAccessStream = unsafe { CreateRandomAccessStreamOnFile(PCWSTR(wide.as_ptr()), 1)? };
            let transcoder = MediaTranscoder::new()?;
            transcoder.SetHardwareAccelerationEnabled(true)?;
            let prepared = transcoder.PrepareMediaStreamSourceTranscodeAsync(&source, &stream, &profile)?.join()?;
            Ok((prepared, stream, source))
        })();
        let (prepared, stream, _source) = match started {
            Ok(p) => p,
            Err(e) => {
                let msg = format!("the video encoder couldn't start ({})", e.message());
                let _ = ready.send(Err(msg.clone()));
                return Err(msg);
            }
        };
        match prepared.CanTranscode() {
            Ok(true) => {}
            _ => {
                let why = prepared.FailureReason().map(|r| r.0).unwrap_or(-1);
                let msg = format!("Windows can't write this video (reason {why})");
                let _ = ready.send(Err(msg.clone()));
                return Err(msg);
            }
        }
        let _ = ready.send(Ok(()));
        let result = prepared.TranscodeAsync().and_then(|op| op.join()).map_err(|e| format!("the video couldn't be written ({})", e.message()));
        let _ = stream.FlushAsync().and_then(|op| op.join());
        drop(stream);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_even_and_the_bitrate_sensible() {
        assert_eq!(even(1281), 1280);
        assert_eq!(even(720), 720);
        assert_eq!(even(1), 2);
        assert_eq!(bitrate(1920, 1080), 12_441_600);
        assert_eq!(bitrate(320, 200), 3_000_000);
        assert_eq!(bitrate(3840, 2160), 20_000_000);
    }
}
