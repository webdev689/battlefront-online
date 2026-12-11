//! Counting the galaxy's pauses (`galacticpause.js`): pauses asked for by the story and the game nest, and the
//! player's own pause is one of them. Restarting the music and the pause shell are the client's.

/// The galaxy's pause: how many asked for it, whether time is stopped, and whether the player paused it
/// (`galacticPauseCount`, `paused`, `userPaused`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pause {
    pub count: u32,
    pub paused: bool,
    pub user_paused: bool,
}

impl Pause {
    /// Asks for a pause or lets one go (`pauseGalactic`): the first asked stops time, and letting the last go starts
    /// it, where the client restarts the galaxy's music; letting go with none asked does nothing. Whether time started.
    pub fn pause(&mut self, on: bool) -> bool {
        let count = self.count;
        if on {
            self.count = count + 1;
            if count == 0 {
                self.paused = true;
            }
        } else if count > 0 {
            self.count = count - 1;
            if count == 1 {
                self.paused = false;
                return true;
            }
        }
        false
    }

    /// The player pauses or unpauses (`userPauseGalactic`), unless already so, or pausing while another pause holds:
    /// counted as one pause. Whether it changed, for the client's interface pause and shell to follow; and whether
    /// time started.
    pub fn user_pause(&mut self, on: bool) -> (bool, bool) {
        if self.user_paused == on || (on && self.count > 0) {
            return (false, false);
        }
        self.user_paused = on;
        (true, self.pause(on))
    }
}
