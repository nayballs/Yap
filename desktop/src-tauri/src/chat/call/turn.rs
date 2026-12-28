//! **When you've finished talking** on a call: the turn detector. Pure, fed
//! one 30 ms frame at a time with how likely it is to be speech (Silero VAD,
//! or [`EnergyGate`] when it isn't there), and asking Smart Turn
//! (`smart_turn.rs`) whether a pause sounds like the end of what you meant
//! to say.
//!
//! The "Stop listening when I pause" of October 2026 ended a question at
//! the first pause, half asked: a pause to think isn't the end. So a pause
//! only *asks*: after [`FIRST_ASK`] of quiet, Smart Turn hears the turn's
//! last 8 s and says whether it sounded finished (intonation, not words);
//! not finished, it's asked again at [`ASKS`], and a long enough quiet
//! ([`GIVE_UP`]) ends the turn anyway. With no Smart Turn (a build without
//! the engines, its model not there yet), only a longer quiet ends it
//! ([`QUIET_ONLY`]).
//!
//! While Yap speaks, talking over it is a **barge-in** only after
//! [`BARGE_IN`] of speech at a higher bar ([`Detector::frame`]'s `yap_speaking`):
//! what's left of Yap's own voice after echo cancellation is short and
//! quiet, a person talking over it isn't.

/// One frame: 30 ms at 16 kHz.
pub const FRAME: usize = 480;
/// Frames of speech in a row that start a turn (90 ms).
pub const ONSET: u32 = 3;
/// …while Yap is speaking: a barge-in (300 ms).
pub const BARGE_IN: u32 = 10;
/// The audio kept from before the turn starts (750 ms), so its first sound
/// isn't cut. Talking over Yap needs 300 ms at a higher bar, and a first word
/// under Yap's voice often scores below it: at 300 ms a Yap Lab run lost it
/// ("Put the action items first" heard as "The action items first", 28 Dec 2026).
pub const PREROLL: usize = 25 * FRAME;
/// Quiet frames before Smart Turn is first asked (300 ms: a breath mid-
/// sentence is shorter, and each ask is 200 ms or more of CPU).
pub const FIRST_ASK: u32 = 10;
/// Quiet frames at which it's asked again (600 ms, 1.2 s).
pub const ASKS: [u32; 2] = [20, 40];
/// Quiet frames that end a turn whatever Smart Turn says (2.4 s).
pub const GIVE_UP: u32 = 80;
/// Quiet frames that end a turn with no Smart Turn to ask (1.5 s).
pub const QUIET_ONLY: u32 = 50;
/// Speech frames a turn needs, else it was a cough or a click (300 ms).
pub const MIN_SPEECH: u32 = 10;
/// The longest turn (90 s): it ends there, said or not.
pub const MAX_FRAMES: usize = 3000;
/// Smart Turn's "finished" from this probability.
pub const COMPLETE: f32 = 0.5;

/// Speech from this probability (Yap quiet / Yap speaking), quiet below the
/// lower one.
pub const SPEECH: f32 = 0.5;
pub const SPEECH_OVER_YAP: f32 = 0.7;
pub const QUIET: f32 = 0.35;

/// What a frame changed.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// You started talking (Yap quiet).
    Onset,
    /// You talked over Yap: stop its voice; the turn has begun.
    BargeIn,
    /// The turn is over: its audio (16 kHz mono, with the pre-roll).
    End(Vec<f32>),
    /// The turn was too short to be one (a cough, a click).
    Dropped,
}

#[derive(Debug, Default)]
pub struct Detector {
    preroll: std::collections::VecDeque<f32>,
    turn: Option<Turn>,
    run: u32,
}

#[derive(Debug, Default)]
struct Turn {
    audio: Vec<f32>,
    speech: u32,
    quiet: u32,
    frames: usize,
}

impl Detector {
    pub fn new() -> Detector {
        Detector::default()
    }

    /// In a turn now.
    pub fn in_turn(&self) -> bool {
        self.turn.is_some()
    }

    /// The turn's audio so far (for the live words over the box), and how
    /// many quiet frames it ends with.
    pub fn so_far(&self) -> Option<(&[f32], u32)> {
        self.turn.as_ref().map(|t| (t.audio.as_slice(), t.quiet))
    }

    /// Forget everything (muted, Yap's own question card, the call's end).
    pub fn reset(&mut self) {
        *self = Detector::default();
    }

    /// One frame (`FRAME` samples) and its speech probability. `judge`:
    /// Smart Turn's probability that the turn so far is finished (`None`:
    /// no Smart Turn). `yap_speaking`: Yap's voice is playing.
    pub fn frame(&mut self, frame: &[f32], prob: f32, yap_speaking: bool, judge: &mut dyn FnMut(&[f32]) -> Option<f32>) -> Option<Event> {
        let bar = if yap_speaking { SPEECH_OVER_YAP } else { SPEECH };
        let speech = prob >= bar;
        let Some(turn) = self.turn.as_mut() else {
            self.run = if speech { self.run + 1 } else { 0 };
            self.preroll.extend(frame.iter().copied());
            while self.preroll.len() > PREROLL {
                self.preroll.pop_front();
            }
            let needed = if yap_speaking { BARGE_IN } else { ONSET };
            if self.run < needed {
                return None;
            }
            let audio: Vec<f32> = self.preroll.drain(..).collect();
            self.turn = Some(Turn { audio, speech: self.run, quiet: 0, frames: self.run as usize });
            self.run = 0;
            return Some(if yap_speaking { Event::BargeIn } else { Event::Onset });
        };
        turn.audio.extend_from_slice(frame);
        turn.frames += 1;
        // Only a quiet frame counts towards the end: a soft syllable that
        // isn't sure speech (between QUIET and the bar, more often while Yap
        // speaks and its echo is taken out) still means you're talking (28 Dec
        // 2026: those frames counted for nothing, so a pause went on across
        // them and the turn ended mid-sentence).
        if speech {
            turn.speech += 1;
        }
        if prob < QUIET {
            turn.quiet += 1;
        } else {
            turn.quiet = 0;
        }
        let q = turn.quiet;
        let end = if turn.frames >= MAX_FRAMES {
            true
        } else if q == 0 {
            false
        } else if q >= GIVE_UP {
            true
        } else if q == FIRST_ASK || ASKS.contains(&q) || q == QUIET_ONLY {
            match judge(&turn.audio) {
                Some(p) => p >= COMPLETE,
                None => q >= QUIET_ONLY,
            }
        } else {
            false
        };
        if !end {
            return None;
        }
        let turn = self.turn.take().unwrap_or_default();
        if turn.speech < MIN_SPEECH {
            return Some(Event::Dropped);
        }
        // The quiet at the end isn't sent: the speech model needs only a
        // little of it.
        let keep = turn.audio.len().saturating_sub((turn.quiet as usize).saturating_sub(10) * FRAME);
        let mut audio = turn.audio;
        audio.truncate(keep);
        Some(Event::End(audio))
    }
}

/// Words a sentence doesn't end on (28 Dec 2026: "And do some work in this
/// and also", "Can you get a task in the thread to do a long" went off as
/// turns). Lower case, no punctuation.
const UNFINISHED: &[&str] = &[
    "and", "also", "but", "so", "or", "to", "the", "a", "an", "of", "with", "for", "in", "on", "at", "from", "into", "if",
    "because", "that", "which", "then", "like", "um", "uh", "erm", "my", "your", "our", "their", "this", "these", "those",
    "is", "are", "was", "can", "could", "would", "should", "will", "i", "we", "you", "it's", "about", "just", "maybe",
    "um,", "long", "some", "more", "do", "get", "make", "as", "than", "by",
];

/// **Does what was heard stop mid-sentence?** Its last word is one a
/// sentence doesn't end on, or it trails off ("…", "-", ","). Then the call
/// waits a little for the rest. Pure.
pub fn sounds_unfinished(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() {
        return false;
    }
    if t.ends_with("...") || t.ends_with('…') || t.ends_with(',') || t.ends_with('-') || t.ends_with('—') {
        return true;
    }
    if t.ends_with('?') || t.ends_with('!') {
        return false;
    }
    let last = t.trim_end_matches(['.', ' ']).rsplit(char::is_whitespace).next().unwrap_or("").to_lowercase();
    UNFINISHED.contains(&last.as_str())
}

/// **Speech by loudness**, where Silero isn't there (a build without the
/// engines, its model not downloaded yet): a frame's level against a noise
/// floor that follows the room, as a probability. Pure.
#[derive(Debug)]
pub struct EnergyGate {
    floor_db: f32,
}

impl Default for EnergyGate {
    fn default() -> Self {
        EnergyGate { floor_db: -60.0 }
    }
}

impl EnergyGate {
    pub fn prob(&mut self, frame: &[f32]) -> f32 {
        let rms = (frame.iter().map(|v| v * v).sum::<f32>() / frame.len().max(1) as f32).sqrt();
        let db = 20.0 * rms.max(1e-6).log10();
        // The floor falls at once to a quieter frame and rises slowly.
        self.floor_db = if db < self.floor_db { db } else { self.floor_db + 0.05 * (db - self.floor_db).min(10.0) };
        self.floor_db = self.floor_db.clamp(-80.0, -25.0);
        ((db - self.floor_db - 9.0) / 12.0).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_words_between_quiet_and_speech_keep_the_turn_open() {
        let mut d = Detector::new();
        let mut never = |_: &[f32]| Some(0.0f32);
        run(&mut d, ONSET as usize + MIN_SPEECH as usize, 0.9, false, &mut never);
        // Unsure frames (0.4: not speech, not quiet) for longer than GIVE_UP:
        // still talking, the turn stays open.
        assert!(run(&mut d, GIVE_UP as usize + 10, 0.4, false, &mut never).is_empty());
        assert!(d.in_turn());
    }

    #[test]
    fn a_sentence_cut_off_mid_way_sounds_unfinished() {
        assert!(sounds_unfinished("And do some work in this and also"));
        assert!(sounds_unfinished("Can you get a task in the thread to do a long"));
        assert!(sounds_unfinished("Can you get a task in the thread to do a long."));
        assert!(sounds_unfinished("So what I want is..."));
        assert!(!sounds_unfinished("Run the tests and tell me what fails."));
        assert!(!sounds_unfinished("Hello?"));
        assert!(!sounds_unfinished("Can you hear me, can you?"));
        assert!(!sounds_unfinished(""));
    }

    fn run(d: &mut Detector, frames: usize, prob: f32, yap: bool, judge: &mut dyn FnMut(&[f32]) -> Option<f32>) -> Vec<Event> {
        (0..frames).filter_map(|_| d.frame(&[0.1; FRAME], prob, yap, judge)).collect()
    }

    #[test]
    fn a_turn_starts_after_90_ms_of_speech_and_ends_when_smart_turn_says_finished() {
        let mut d = Detector::new();
        let mut asked = 0;
        let mut judge = |_: &[f32]| {
            asked += 1;
            Some(0.9)
        };
        assert_eq!(run(&mut d, 2, 0.9, false, &mut judge), vec![]);
        assert_eq!(run(&mut d, 1, 0.9, false, &mut judge), vec![Event::Onset]);
        assert!(run(&mut d, 30, 0.9, false, &mut judge).is_empty());
        let ev = run(&mut d, FIRST_ASK as usize, 0.1, false, &mut judge);
        assert!(matches!(ev.as_slice(), [Event::End(a)] if a.len() > 30 * FRAME));
        assert_eq!(asked, 1);
        assert!(!d.in_turn());
    }

    #[test]
    fn a_pause_that_doesnt_sound_finished_keeps_listening_until_it_does_or_too_long() {
        let mut d = Detector::new();
        let mut never = |_: &[f32]| Some(0.1);
        run(&mut d, 40, 0.9, false, &mut never);
        // Asked at 210 ms, 600 ms, 1.2 s and 1.5 s: no; ends at 2.4 s.
        assert!(run(&mut d, (GIVE_UP - 1) as usize, 0.1, false, &mut never).is_empty());
        assert!(matches!(run(&mut d, 1, 0.1, false, &mut never).as_slice(), [Event::End(_)]));
        // Talking again in the pause carries the turn on.
        let mut d = Detector::new();
        run(&mut d, 40, 0.9, false, &mut never);
        assert!(run(&mut d, 30, 0.1, false, &mut never).is_empty());
        assert!(run(&mut d, 20, 0.9, false, &mut never).is_empty());
        let mut yes = |_: &[f32]| Some(0.8);
        assert!(matches!(run(&mut d, FIRST_ASK as usize, 0.1, false, &mut yes).as_slice(), [Event::End(_)]));
    }

    #[test]
    fn without_smart_turn_only_a_long_quiet_ends_the_turn() {
        let mut d = Detector::new();
        let mut none = |_: &[f32]| None;
        run(&mut d, 40, 0.9, false, &mut none);
        assert!(run(&mut d, (QUIET_ONLY - 1) as usize, 0.1, false, &mut none).is_empty());
        assert!(matches!(run(&mut d, 1, 0.1, false, &mut none).as_slice(), [Event::End(_)]));
    }

    #[test]
    fn talking_over_yap_needs_300_ms_and_a_higher_bar() {
        let mut d = Detector::new();
        let mut judge = |_: &[f32]| Some(0.9);
        // Yap's own voice leaking through at 0.6 never counts.
        assert!(run(&mut d, 50, 0.6, true, &mut judge).is_empty());
        assert!(run(&mut d, (BARGE_IN - 1) as usize, 0.9, true, &mut judge).is_empty());
        assert_eq!(run(&mut d, 1, 0.9, true, &mut judge), vec![Event::BargeIn]);
        assert!(d.in_turn());
    }

    #[test]
    fn a_cough_is_dropped_and_the_quiet_at_the_end_mostly_isnt_sent() {
        let mut d = Detector::new();
        let mut judge = |_: &[f32]| Some(0.9);
        run(&mut d, 5, 0.9, false, &mut judge);
        assert_eq!(run(&mut d, FIRST_ASK as usize, 0.1, false, &mut judge), vec![Event::Dropped]);
        let mut none = |_: &[f32]| None;
        run(&mut d, 40, 0.9, false, &mut none);
        let ev = run(&mut d, QUIET_ONLY as usize, 0.1, false, &mut none);
        let [Event::End(a)] = ev.as_slice() else { panic!("{ev:?}") };
        // The onset's 3 frames (all the pre-roll had after the cough), 37
        // more of speech and 10 of the quiet.
        assert_eq!(a.len(), (3 + 37 + 10) * FRAME);
    }

    #[test]
    fn the_loudness_gate_follows_the_room() {
        let mut g = EnergyGate::default();
        let hum = vec![0.003; FRAME];
        for _ in 0..200 {
            assert!(g.prob(&hum) < 0.3);
        }
        let voice: Vec<f32> = (0..FRAME).map(|i| if i % 2 == 0 { 0.2 } else { -0.2 }).collect();
        assert!(g.prob(&voice) > 0.9);
    }
}
