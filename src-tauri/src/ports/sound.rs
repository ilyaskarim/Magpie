use crate::domain::error::CoreResult;

/// Plays short sounds without blocking.
pub trait SoundPlayer {
    /// Starts playing a complete WAV file held in memory.
    fn play(&self, wav: Vec<u8>) -> CoreResult<()>;
}

#[cfg(test)]
pub mod fakes {
    use std::cell::RefCell;

    use super::*;

    /// Records every WAV it was asked to play.
    #[derive(Default)]
    pub struct FakePlayer {
        pub played: RefCell<Vec<Vec<u8>>>,
    }

    impl SoundPlayer for FakePlayer {
        fn play(&self, wav: Vec<u8>) -> CoreResult<()> {
            self.played.borrow_mut().push(wav);
            Ok(())
        }
    }
}
