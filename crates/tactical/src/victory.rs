//! Victory in a battle (`tacticalvictory.js`): a request names the winning team, and the battle ends once its countdown
//! of frames runs out. Requests made while victory is held back wait until it is let go; a win the player may retry
//! stops at its last frame and offers the retry instead.

/// A battle won (the reference's `winner`): by which team, how (the reference's victory type), the frames left before
/// it ends, whether to keep its notice quiet, and whether the player is offered a retry.
#[derive(Debug, Clone, PartialEq)]
pub struct Win<T> {
    pub team: T,
    pub kind: u32,
    pub frames: f64,
    pub quiet: bool,
    pub retry: bool,
    retry_shown: bool,
}

/// A request held back until victory is let go.
#[derive(Debug, Clone, PartialEq)]
struct Held<T> {
    team: T,
    kind: u32,
    frames: f64,
    quiet: bool,
}

/// What a battle's victory tells its caller, in the order it happens: a team has won (the reference's `notify`), or
/// the player is offered a retry (`onRetry`).
#[derive(Debug, Clone, PartialEq)]
pub enum Told<T> {
    Won(Win<T>),
    RetryOffered,
}

/// A battle's victory (`TacticalVictory`).
#[derive(Debug, Clone, PartialEq)]
pub struct TacticalVictory<T> {
    winner: Option<Win<T>>,
    finished: bool,
    /// The first request held back: the reference keeps each, once for each team and kind, but only the first can
    /// win, those after it refused once it has.
    held: Option<Held<T>>,
    told: Vec<Told<T>>,
}

impl<T> Default for TacticalVictory<T> {
    fn default() -> Self {
        Self { winner: None, finished: false, held: None, told: Vec::new() }
    }
}

impl<T: Clone + PartialEq> TacticalVictory<T> {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub const fn winner(&self) -> Option<&Win<T>> {
        self.winner.as_ref()
    }

    /// Whether the battle has ended.
    #[must_use]
    pub const fn finished(&self) -> bool {
        self.finished
    }

    /// What it has told since last asked, oldest first.
    pub fn told(&mut self) -> Vec<Told<T>> {
        std::mem::take(&mut self.told)
    }

    /// Asks that a team win (`request`): false where a team has won already. While victory is held back the first
    /// request waits; else the team wins, offered a retry where `retry` says so.
    pub fn request(
        &mut self,
        team: T,
        kind: u32,
        frames: f64,
        held_back: bool,
        quiet: bool,
        retry: impl Fn(&T) -> bool,
    ) -> bool {
        if self.winner.is_some() {
            return false;
        }
        if held_back {
            self.held.get_or_insert(Held { team, kind, frames, quiet });
            return true;
        }
        let retry = retry(&team);
        let win = Win { team, kind, frames, quiet, retry, retry_shown: false };
        self.told.push(Told::Won(win.clone()));
        self.winner = Some(win);
        true
    }

    /// One frame (`update`): lets the waiting request go where victory is no longer held back, else runs `test` to
    /// find a winner, then counts the winner's frames down. The win once its frames are out and it is not held back.
    pub fn update(
        &mut self,
        held_back: bool,
        retry: impl Fn(&T) -> bool,
        test: impl FnOnce(&mut Self),
    ) -> Option<Win<T>> {
        if self.finished {
            return None;
        }
        if !held_back && let Some(held) = self.held.take() {
            self.request(held.team, held.kind, held.frames, false, held.quiet, &retry);
        }
        if self.winner.is_none() && !held_back {
            test(self);
        }
        let win = self.winner.as_mut()?;
        if win.frames > 0.0 {
            win.frames -= 1.0;
        }
        if win.retry && win.frames <= 1.0 && !held_back {
            win.frames = 1.0;
            if !win.retry_shown {
                win.retry_shown = true;
                self.told.push(Told::RetryOffered);
            }
            return None;
        }
        if win.frames > 0.0 || held_back {
            return None;
        }
        self.finished = true;
        Some(win.clone())
    }
}
