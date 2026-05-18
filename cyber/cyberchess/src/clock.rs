use chesslib::Color;
use std::time::{Duration, Instant};

pub struct ChessClock {
    white_remaining: Duration,
    black_remaining: Duration,
    active: Option<Color>,
    last_tick: Instant,
}

impl ChessClock {
    pub fn new(duration_per_side: Duration) -> Self {
        ChessClock {
            white_remaining: duration_per_side,
            black_remaining: duration_per_side,
            active: None,
            last_tick: Instant::now(),
        }
    }

    pub fn start(&mut self, color: Color) {
        self.active = Some(color);
        self.last_tick = Instant::now();
    }

    pub fn switch(&mut self) {
        if let Some(color) = self.active {
            self.consume_elapsed(color);
            self.active = Some(color.opponent());
            self.last_tick = Instant::now();
        }
    }
    pub fn tick(&mut self) -> Option<Color> {
        if let Some(color) = self.active {
            self.consume_elapsed(color);
            let remaining = self.remaining(color);
            if remaining.is_zero() {
                return Some(color);
            }
        }
        None
    }

    pub fn pause(&mut self) {
        if let Some(color) = self.active {
            self.consume_elapsed(color);
        }
        self.active = None;
    }

    pub fn remaining(&self, color: Color) -> Duration {
        match color {
            Color::White => self.white_remaining,
            Color::Black => self.black_remaining,
        }
    }

    pub fn active_color(&self) -> Option<Color> {
        self.active
    }

    pub fn format_time(duration: Duration) -> String {
        let total_secs = duration.as_secs();
        let mins = total_secs / 60;
        let secs = total_secs % 60;
        format!("{:02}:{:02}", mins, secs)
    }

    fn consume_elapsed(&mut self, color: Color) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_tick);
        self.last_tick = now;

        let remaining = match color {
            Color::White => &mut self.white_remaining,
            Color::Black => &mut self.black_remaining,
        };
        *remaining = remaining.saturating_sub(elapsed);
    }
}
