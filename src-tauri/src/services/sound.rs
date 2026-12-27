//! Playing the copy and paste sounds the user chose.

use crate::domain::Settings;
use crate::domain::sound::{SoundKind, wav};
use crate::ports::SoundPlayer;
use crate::services::paste::PasteOutcome;

/// Plays the sound for `kind`. A sound that fails is only logged: it must
/// never get in the way of copying or pasting.
pub fn play(player: &dyn SoundPlayer, settings: &Settings, kind: SoundKind) {
    let name = match kind {
        SoundKind::Copy => settings.copy_sound,
        SoundKind::Paste => settings.paste_sound,
    };
    if let Some(wav) = wav(name, kind, settings.volume)
        && let Err(e) = player.play(wav)
    {
        eprintln!("{e}");
    }
}

/// Which sound a paste makes: only copying sounds like a copy.
pub fn for_paste(outcome: PasteOutcome) -> SoundKind {
    match outcome {
        PasteOutcome::Pasted => SoundKind::Paste,
        PasteOutcome::CopiedOnly(_) => SoundKind::Copy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::sound::SoundName;
    use crate::ports::sound::fakes::FakePlayer;
    use crate::services::paste::CopiedOnlyReason;

    #[test]
    fn plays_the_chosen_sound_or_nothing() {
        let player = FakePlayer::default();
        let mut settings = Settings {
            copy_sound: SoundName::Tap,
            paste_sound: SoundName::None,
            ..Settings::default()
        };
        play(&player, &settings, SoundKind::Paste);
        assert!(player.played.borrow().is_empty());
        play(&player, &settings, SoundKind::Copy);
        let expected = wav(SoundName::Tap, SoundKind::Copy, 60).unwrap();
        assert_eq!(*player.played.borrow(), [expected]);
        settings.volume = 0;
        play(&player, &settings, SoundKind::Copy);
        assert_eq!(player.played.borrow().len(), 1);
    }

    #[test]
    fn copy_only_sounds_like_a_copy() {
        assert_eq!(for_paste(PasteOutcome::Pasted), SoundKind::Paste);
        let copied = PasteOutcome::CopiedOnly(CopiedOnlyReason::NotTrusted);
        assert_eq!(for_paste(copied), SoundKind::Copy);
    }
}
