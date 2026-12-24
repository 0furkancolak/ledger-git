//! Decides when to look for changes made by other programs.

use std::time::{Duration, Instant};

const SHORTEST_PAUSE: Duration = Duration::from_secs(2);
/// In a large repository, where looking takes long, git should still be idle most of the time.
const PAUSE_PER_EFFORT: u32 = 10;

pub struct RefreshTimer {
    last_look: Instant,
    pause: Duration,
}

impl RefreshTimer {
    pub fn new() -> Self {
        Self { last_look: Instant::now(), pause: SHORTEST_PAUSE }
    }

    pub fn is_due(&self) -> bool {
        self.last_look.elapsed() >= self.pause
    }

    pub fn finished(&mut self, effort: Duration) {
        self.last_look = Instant::now();
        self.pause = SHORTEST_PAUSE.max(effort * PAUSE_PER_EFFORT);
    }
}
