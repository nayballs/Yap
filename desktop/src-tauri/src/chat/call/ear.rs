//! **The call's ear**: how likely each 30 ms frame is to be speech, and
//! whether a pause sounds finished. Silero VAD and Smart Turn on Yap's own
//! ONNX Runtime (`ort`, the one transcribe-rs and Kokoro use) in a build
//! with the engines and once their models are downloaded (`models.rs`);
//! else loudness ([`turn::EnergyGate`]) and no Smart Turn, so only a longer
//! pause ends a turn.

use super::turn;

pub struct Ear {
    gate: turn::EnergyGate,
    #[cfg(feature = "engines")]
    silero: Option<transcribe_rs::vad::SileroVad>,
    #[cfg(feature = "engines")]
    smart: Option<smart::SmartTurn>,
}

impl Ear {
    /// The models there now; the gate otherwise.
    pub fn open() -> Ear {
        #[cfg(feature = "engines")]
        {
            let silero = super::models::installed(&super::models::SILERO)
                .then(|| transcribe_rs::vad::SileroVad::new(super::models::path(&super::models::SILERO), 0.5))
                .and_then(|r| r.map_err(|e| tracing::warn!(error = %e, "Call: Silero VAD didn't load")).ok());
            let smart = super::models::installed(&super::models::SMART_TURN)
                .then(|| smart::SmartTurn::load(&super::models::path(&super::models::SMART_TURN)))
                .and_then(|r| r.map_err(|e| tracing::warn!(error = %e, "Call: Smart Turn didn't load")).ok());
            tracing::info!(silero = silero.is_some(), smart_turn = smart.is_some(), "Call: the ear");
            Ear { gate: turn::EnergyGate::default(), silero, smart }
        }
        #[cfg(not(feature = "engines"))]
        {
            tracing::info!("Call: the ear on loudness (no engines in this build)");
            Ear { gate: turn::EnergyGate::default() }
        }
    }

    /// Both models loaded.
    #[cfg(feature = "engines")]
    pub fn has_models(&self) -> bool {
        self.silero.is_some() && self.smart.is_some()
    }

    /// The frame's speech probability.
    pub fn prob(&mut self, frame: &[f32]) -> f32 {
        let loud = self.gate.prob(frame);
        #[cfg(feature = "engines")]
        if let Some(v) = self.silero.as_mut() {
            if let Ok(p) = v.speech_probability(frame) {
                return p;
            }
        }
        loud
    }

    /// Smart Turn's probability that `audio` (the turn so far) is finished.
    pub fn judge(&mut self, audio: &[f32]) -> Option<f32> {
        #[cfg(feature = "engines")]
        if let Some(s) = self.smart.as_mut() {
            return s.complete(audio);
        }
        let _ = audio;
        None
    }

    /// Forget the frames heard (a new turn after Yap spoke, muted).
    pub fn reset(&mut self) {
        #[cfg(feature = "engines")]
        if let Some(v) = self.silero.as_mut() {
            transcribe_rs::vad::Vad::reset(v);
        }
    }
}

#[cfg(feature = "engines")]
mod smart {
    use std::path::Path;

    use ort::session::builder::GraphOptimizationLevel;
    use ort::session::Session;
    use ort::value::Tensor;

    use super::super::mel;

    pub struct SmartTurn {
        session: Session,
        mel: mel::Mel,
    }

    impl SmartTurn {
        pub fn load(path: &Path) -> Result<SmartTurn, String> {
            let err = |e: ort::Error<ort::session::builder::SessionBuilder>| e.to_string();
            let session = Session::builder()
                .map_err(|e| e.to_string())?
                .with_optimization_level(GraphOptimizationLevel::Level3)
                .map_err(err)?
                .with_intra_threads(2)
                .map_err(err)?
                .with_inter_threads(1)
                .map_err(err)?
                .with_intra_op_spinning(false)
                .map_err(err)?
                .commit_from_file(path)
                .map_err(|e| e.to_string())?;
            Ok(SmartTurn { session, mel: mel::Mel::new() })
        }

        pub fn complete(&mut self, audio: &[f32]) -> Option<f32> {
            let started = std::time::Instant::now();
            let features = self.mel.features(audio);
            let x = Tensor::from_array((vec![1i64, mel::MELS as i64, mel::FRAMES as i64], features)).ok()?;
            let outputs = self.session.run(vec![("input_features".to_string(), ort::session::SessionInputValue::from(x))]).ok()?;
            let (_, data) = outputs[0].try_extract_tensor::<f32>().ok()?;
            let p = data.first().copied().filter(|p| p.is_finite())?;
            tracing::debug!(ms = started.elapsed().as_millis() as u64, p, "Call: Smart Turn");
            Some(p)
        }
    }
}

/// The real models through Yap's own code, against onnxruntime in Python
/// (`transformers`' feature extractor + the same file gave 0.978 on this
/// signal). Needs the two files: `YAP_CALL_MODELS=<dir> cargo test
/// --features engines -- --ignored chat::call::ear`.
#[cfg(all(test, feature = "engines"))]
mod tests {
    use super::*;

    fn dir() -> std::path::PathBuf {
        std::env::var("YAP_CALL_MODELS").expect("YAP_CALL_MODELS").into()
    }

    #[test]
    #[ignore = "needs the downloaded models"]
    fn smart_turn_matches_python() {
        let mut s = smart::SmartTurn::load(&dir().join(super::super::models::SMART_TURN.file)).unwrap();
        let r = 16_000.0f32;
        let a: Vec<f32> = (0..16_000)
            .map(|i| {
                let t = i as f32 / r;
                0.25 * (t * 300.0 * std::f32::consts::TAU).sin() + 0.1 * t * (t * 2500.0 * std::f32::consts::TAU).sin()
            })
            .collect();
        let p = s.complete(&a).unwrap();
        assert!((p - 0.978).abs() < 0.02, "Smart Turn gave {p}");
    }

    #[test]
    #[ignore = "needs the downloaded models"]
    fn silero_hears_silence_as_silence() {
        let mut v = transcribe_rs::vad::SileroVad::new(dir().join(super::super::models::SILERO.file), 0.5).unwrap();
        let quiet = vec![0.0f32; turn::FRAME];
        for _ in 0..10 {
            let p = v.speech_probability(&quiet).unwrap();
            assert!(p < 0.2, "silence at {p}");
        }
    }
}
