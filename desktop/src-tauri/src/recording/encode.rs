//! **The video**: frames on the GPU into an H.264 MP4, with Windows' own
//! encoder (Windows only; nothing to download, no ffmpeg).
//!
//! A `MediaStreamSource` hands the frames, as Direct3D 11 surfaces, to a
//! `MediaTranscoder` writing an MP4 (H.264): the pattern Windows'
//! own media APIs give for it (`MediaStreamSample::CreateFromDirect3D11Surface`,
//! `PrepareMediaStreamSourceTranscodeAsync`), as screen recorders built on
//! Windows.Graphics.Capture use it. The transcoder asks for each sample
//! (`SampleRequested`) and the handler waits for the next frame; a `None`
//! ends the stream, and the file is finished when the transcode returns.
//! Hardware encoding where the graphics card has it, Windows' software
//! encoder where not.
//!
//! Sizes are even (H.264's 4:2:0 needs it): [`even`].
//!
//! **Your voice in it** (12 Dec 2026, the maintainer: "I'd like to hear my own
//! voice … in the recording"): with what you say being heard
//! (`recording/voice.rs`), the microphone's sound goes in too — a second
//! stream of the same source, 16-bit PCM at [`SOUND_RATE`] mono, written as
//! AAC. It comes as [`SoundIn`] pieces, gapless from the video's start (the
//! microphone's side pads its own gaps), each stamped by the samples before
//! it. Dropped, `SoundIn` ends the sound; should it never end, the sound
//! stops 2 s after the last frame. Claude's recordings, or with "what I say"
//! off: no sound, as before.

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

/// The sound's rate: AAC's own, mono, 16-bit.
pub const SOUND_RATE: u32 = 48_000;

/// A piece of the sound; `None` ends it.
type SoundPiece = Option<Vec<i16>>;

/// **The sound's way in** (the microphone's side): pieces in order, gapless
/// from the video's start. Dropped, it ends the sound (a moment of silence
/// first if nothing came, so the video's sound track is never empty).
pub struct SoundIn {
    tx: mpsc::Sender<SoundPiece>,
    sent: usize,
}

impl SoundIn {
    pub fn send(&mut self, samples: Vec<i16>) {
        if samples.is_empty() {
            return;
        }
        self.sent += samples.len();
        let _ = self.tx.send(Some(samples));
    }

    /// Samples sent so far.
    pub fn sent(&self) -> usize {
        self.sent
    }
}

impl Drop for SoundIn {
    fn drop(&mut self) {
        if self.sent == 0 {
            let _ = self.tx.send(Some(vec![0; (SOUND_RATE / 10) as usize]));
        }
        let _ = self.tx.send(None);
    }
}

/// The encoder's side of the sound.
pub struct SoundOut {
    #[cfg_attr(not(windows), allow(dead_code))]
    rx: mpsc::Receiver<SoundPiece>,
}

/// A sound's two ends.
pub fn sound() -> (SoundIn, SoundOut) {
    let (tx, rx) = mpsc::channel();
    (SoundIn { tx, sent: 0 }, SoundOut { rx })
}

/// `samples` (−1…1) as 16-bit. Pure.
pub fn to_i16(samples: &[f32]) -> Vec<i16> {
    samples.iter().map(|s| (s.clamp(-1.0, 1.0) * 32_767.0).round() as i16).collect()
}

/// Silence to put before a piece of `incoming` samples so the sound keeps
/// to the clock, `elapsed` samples after the video's start with `sent` sent:
/// the first piece starts at its moment, and a microphone that stalled
/// (a quarter second behind) catches up with quiet. Pure.
pub fn lead_in(sent: usize, incoming: usize, elapsed: usize) -> usize {
    let due = elapsed.saturating_sub(sent + incoming);
    if sent == 0 || due > SOUND_RATE as usize / 4 {
        due
    } else {
        0
    }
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
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use windows::core::Interface;
    use windows::Media::Core::{
        AudioStreamDescriptor, MediaStreamSample, MediaStreamSource, MediaStreamSourceSampleRequestedEventArgs, MediaStreamSourceStartingEventArgs,
        VideoStreamDescriptor,
    };
    use windows::Media::MediaProperties::{
        AudioEncodingProperties, MediaEncodingProfile, MediaEncodingSubtypes, VideoEncodingProperties, VideoEncodingQuality,
    };
    use windows::Media::Transcoding::MediaTranscoder;
    use windows::Storage::Streams::{DataWriter, IRandomAccessStream};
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
        /// Start writing `path`, `w` × `h` (even), [`FPS`] at most; with
        /// `sound`, its sound too.
        pub fn start(path: &Path, w: u32, h: u32, sound: Option<SoundOut>) -> Result<Encoder, String> {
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
                    run(&out, w, h, rx, sound, ready_tx)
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

    /// The next piece of sound for the transcoder: waits for one; once the
    /// video has ended, gives up after 2 s of none (a sound that never
    /// ended). `None`: the sound is over.
    fn next_sound(rx: &mpsc::Receiver<SoundPiece>, video_over: &AtomicBool) -> Option<Vec<i16>> {
        let mut waited = Duration::ZERO;
        loop {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(piece) => return piece,
                Err(mpsc::RecvTimeoutError::Disconnected) => return None,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if video_over.load(Ordering::SeqCst) {
                        waited += Duration::from_millis(200);
                        if waited >= Duration::from_secs(2) {
                            tracing::info!("recording: the sound never ended; ended with the video");
                            return None;
                        }
                    }
                }
            }
        }
    }

    fn run(
        path: &Path,
        w: u32,
        h: u32,
        rx: Arc<Mutex<mpsc::Receiver<Sample>>>,
        sound: Option<SoundOut>,
        ready: mpsc::Sender<Result<(), String>>,
    ) -> Result<(), String> {
        let with_sound = sound.is_some();
        let started = (|| -> windows::core::Result<_> {
            let props = VideoEncodingProperties::CreateUncompressed(&MediaEncodingSubtypes::Bgra8()?, w, h)?;
            let descriptor = VideoStreamDescriptor::Create(&props)?;
            let source = match &sound {
                Some(_) => {
                    let pcm = AudioEncodingProperties::CreatePcm(SOUND_RATE, 1, 16)?;
                    let audio = AudioStreamDescriptor::Create(&pcm)?;
                    MediaStreamSource::CreateFromDescriptors(&descriptor, &audio)?
                }
                None => MediaStreamSource::CreateFromDescriptor(&descriptor)?,
            };
            source.SetBufferTime(TimeSpan::default())?;
            source.Starting(&TypedEventHandler::<MediaStreamSource, MediaStreamSourceStartingEventArgs>::new(|_, args| {
                if let Some(a) = args.as_ref() {
                    a.Request()?.SetActualStartPosition(TimeSpan::default())?;
                }
                Ok(())
            }))?;
            let samples = Arc::clone(&rx);
            let sound_rx = sound.map(|s| Arc::new(Mutex::new(s.rx)));
            // Sound samples given so far (each piece stamped by them).
            let sound_at = Arc::new(AtomicU64::new(0));
            let video_over = Arc::new(AtomicBool::new(false));
            source.SampleRequested(&TypedEventHandler::<MediaStreamSource, MediaStreamSourceSampleRequestedEventArgs>::new(
                move |_, args| {
                    let Some(a) = args.as_ref() else { return Ok(()) };
                    let request = a.Request()?;
                    let wants_sound = request.StreamDescriptor()?.cast::<AudioStreamDescriptor>().is_ok();
                    if wants_sound {
                        let next = sound_rx.as_ref().and_then(|r| r.lock().ok().and_then(|r| next_sound(&r, &video_over)));
                        match next {
                            Some(piece) => {
                                let at = sound_at.fetch_add(piece.len() as u64, Ordering::SeqCst);
                                let ticks = |n: u64| (n * 10_000_000 / u64::from(SOUND_RATE)) as i64;
                                let bytes: Vec<u8> = piece.iter().flat_map(|s| s.to_le_bytes()).collect();
                                let writer = DataWriter::new()?;
                                writer.WriteBytes(&bytes)?;
                                let sample = MediaStreamSample::CreateFromBuffer(&writer.DetachBuffer()?, TimeSpan { Duration: ticks(at) })?;
                                sample.SetDuration(TimeSpan { Duration: ticks(piece.len() as u64) })?;
                                request.SetSample(&sample)?;
                            }
                            None => request.SetSample(None::<&MediaStreamSample>)?,
                        }
                        return Ok(());
                    }
                    // Waits for the next frame (the transcoder pulls).
                    let next = samples.lock().ok().and_then(|r| r.recv().ok()).flatten();
                    match next {
                        Some(Frame(surface, t)) => {
                            let sample = MediaStreamSample::CreateFromDirect3D11Surface(&surface, TimeSpan { Duration: t })?;
                            request.SetSample(&sample)?;
                        }
                        None => {
                            video_over.store(true, Ordering::SeqCst);
                            request.SetSample(None::<&MediaStreamSample>)?;
                        }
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
            if with_sound {
                profile.SetAudio(&AudioEncodingProperties::CreateAac(SOUND_RATE, 1, 96_000)?)?;
            } else {
                profile.SetAudio(None::<&AudioEncodingProperties>)?;
            }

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

    #[test]
    fn the_sound_keeps_to_the_clock() {
        let q = SOUND_RATE as usize / 4;
        // The first piece starts at its moment: 0.5 s in, 0.1 s of sound.
        assert_eq!(lead_in(0, 4_800, 24_000), 19_200);
        // Arriving on time: nothing added.
        assert_eq!(lead_in(48_000, 4_800, 52_800), 0);
        // A little behind (jitter): nothing added either.
        assert_eq!(lead_in(48_000, 4_800, 52_800 + q - 1), 0);
        // A stalled microphone: quiet up to now.
        assert_eq!(lead_in(48_000, 4_800, 52_800 + 48_000), 48_000);
        // Ahead of the clock: never negative.
        assert_eq!(lead_in(96_000, 4_800, 52_800), 0);
        assert_eq!(to_i16(&[0.0, 1.0, -1.0, 2.0, 0.5]), vec![0, 32_767, -32_767, 32_767, 16_384]);
    }

    #[test]
    fn a_sound_that_brought_nothing_still_has_a_moment_and_ends() {
        let (input, out) = sound();
        drop(input);
        let pieces: Vec<_> = out.rx.try_iter().collect();
        assert_eq!(pieces.len(), 2);
        assert_eq!(pieces[0].as_ref().map(Vec::len), Some(4_800));
        assert!(pieces[1].is_none());
        let (mut input, out) = sound();
        input.send(vec![1; 10]);
        input.send(Vec::new());
        assert_eq!(input.sent(), 10);
        drop(input);
        let pieces: Vec<_> = out.rx.try_iter().collect();
        assert_eq!(pieces, vec![Some(vec![1; 10]), None]);
    }
}
