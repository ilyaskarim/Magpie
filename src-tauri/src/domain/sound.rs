//! The copy and paste sounds, synthesised as short WAV files so nothing has
//! to be bundled. The tones are those of the approved design.

use serde::{Deserialize, Serialize};

const SAMPLE_RATE: u32 = 44_100;
/// Seconds from silence to full volume, and the silent tail after a note.
const ATTACK: f64 = 0.01;
const TAIL: f64 = 0.02;
const SILENCE: f64 = 0.0001;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SoundName {
    Chirp,
    Tap,
    Pop,
    None,
}

/// What the sound is for; each has its own version of every sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SoundKind {
    Copy,
    Paste,
}

/// One tone gliding between two frequencies (Hz), times in seconds.
struct Note {
    from: f64,
    to: f64,
    at: f64,
    length: f64,
}

const fn note(from: f64, to: f64, at: f64, length: f64) -> Note {
    Note {
        from,
        to,
        at,
        length,
    }
}

fn notes(name: SoundName, kind: SoundKind) -> Vec<Note> {
    use SoundKind::{Copy, Paste};
    match (name, kind) {
        (SoundName::Chirp, Copy) => vec![
            note(1900.0, 2700.0, 0.0, 0.07),
            note(2200.0, 3100.0, 0.1, 0.07),
        ],
        (SoundName::Chirp, Paste) => vec![note(2800.0, 1700.0, 0.0, 0.11)],
        (SoundName::Tap, Copy) => vec![note(900.0, 880.0, 0.0, 0.05)],
        (SoundName::Tap, Paste) => vec![note(620.0, 600.0, 0.0, 0.05)],
        (SoundName::Pop, Copy) => vec![note(420.0, 860.0, 0.0, 0.09)],
        (SoundName::Pop, Paste) => vec![note(760.0, 340.0, 0.0, 0.09)],
        (SoundName::None, _) => Vec::new(),
    }
}

/// A 16-bit mono WAV of the sound at `volume` (0 to 100), or `None` if there
/// is nothing to hear.
pub fn wav(name: SoundName, kind: SoundKind, volume: i64) -> Option<Vec<u8>> {
    let notes = notes(name, kind);
    if notes.is_empty() || volume <= 0 {
        return None;
    }
    let peak = volume.min(100) as f64 / 400.0;
    let rate = f64::from(SAMPLE_RATE);
    let end = notes.iter().map(|n| n.at + n.length).fold(0.0, f64::max) + TAIL;
    let mut samples = vec![0.0_f64; (end * rate) as usize];
    for n in &notes {
        let first = (n.at * rate) as usize;
        let mut phase = 0.0_f64;
        for i in 0..(n.length * rate) as usize {
            let t = i as f64 / rate;
            samples[first + i] += phase.sin() * envelope(t, n.length, peak);
            phase += std::f64::consts::TAU * glide(n.from, n.to, t / n.length) / rate;
        }
    }
    Some(encode(&samples))
}

/// Exponential interpolation, like Web Audio's `exponentialRampToValueAtTime`.
fn glide(from: f64, to: f64, progress: f64) -> f64 {
    from * (to / from).powf(progress)
}

fn envelope(t: f64, length: f64, peak: f64) -> f64 {
    if t < ATTACK {
        glide(SILENCE, peak, t / ATTACK)
    } else {
        glide(peak, SILENCE, (t - ATTACK) / (length - ATTACK))
    }
}

fn encode(samples: &[f64]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * f64::from(i16::MAX)) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peak(wav: &[u8]) -> i32 {
        wav[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i32::from(i16::from_le_bytes(*b)).abs())
            .max()
            .unwrap()
    }

    #[test]
    fn every_sound_is_a_well_formed_wav() {
        for name in [SoundName::Chirp, SoundName::Tap, SoundName::Pop] {
            for kind in [SoundKind::Copy, SoundKind::Paste] {
                let w = wav(name, kind, 60).unwrap();
                assert_eq!(&w[..4], b"RIFF");
                assert_eq!(&w[8..16], b"WAVEfmt ");
                let riff = u32::from_le_bytes(w[4..8].try_into().unwrap());
                assert_eq!(riff as usize, w.len() - 8);
                let data = u32::from_le_bytes(w[40..44].try_into().unwrap());
                assert_eq!(data as usize, w.len() - 44);
            }
        }
    }

    #[test]
    fn lengths_follow_the_design() {
        let seconds = |n, k| (wav(n, k, 60).unwrap().len() - 44) as f64 / 2.0 / 44_100.0;
        assert!((seconds(SoundName::Chirp, SoundKind::Copy) - 0.19).abs() < 0.001);
        assert!((seconds(SoundName::Chirp, SoundKind::Paste) - 0.13).abs() < 0.001);
        assert!((seconds(SoundName::Tap, SoundKind::Copy) - 0.07).abs() < 0.001);
    }

    #[test]
    fn volume_scales_and_zero_or_none_is_silent() {
        let at = |v| peak(&wav(SoundName::Pop, SoundKind::Copy, v).unwrap());
        assert!(at(100) > at(50) && at(50) > at(5));
        // Full volume peaks at a quarter of full scale, as in the design.
        assert!((7_000..=8_192).contains(&at(100)), "{}", at(100));
        assert_eq!(wav(SoundName::Pop, SoundKind::Copy, 0), None);
        assert_eq!(wav(SoundName::None, SoundKind::Copy, 60), None);
    }

    #[test]
    fn copy_and_paste_differ() {
        for name in [SoundName::Chirp, SoundName::Tap, SoundName::Pop] {
            assert_ne!(
                wav(name, SoundKind::Copy, 60),
                wav(name, SoundKind::Paste, 60)
            );
        }
    }
}
