use rand::Rng;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};

use crate::theme;

/// A single column of falling matrix rain characters.
pub struct RainDrop {
    pub col: u16,
    pub head_row: f32,
    pub speed: f32,
    pub chars: Vec<char>,
    pub length: usize,
}

pub struct EffectsState {
    pub rain_columns: Vec<RainDrop>,
    pub frame_count: u64,
    pub glitch_active: bool,
    pub glitch_timer: u32,
    width: u16,
    height: u16,
}

const KATAKANA_START: u32 = 0x30A0;
const KATAKANA_END: u32 = 0x30FF;

fn random_rain_char(rng: &mut impl Rng) -> char {
    if rng.random_bool(0.3) {
        let ascii_chars = b"0123456789@#$%&*+=<>{}[]|/\\";
        ascii_chars[rng.random_range(0..ascii_chars.len())] as char
    } else {
        // Katakana-like chars
        let code = rng.random_range(KATAKANA_START..=KATAKANA_END);
        char::from_u32(code).unwrap_or('*')
    }
}

fn make_rain_chars(rng: &mut impl Rng, length: usize) -> Vec<char> {
    (0..length).map(|_| random_rain_char(rng)).collect()
}

impl EffectsState {
    pub fn new(width: u16, height: u16) -> Self {
        let mut rng = rand::rng();
        let num_cols = (width / 3).max(1);
        let mut rain_columns = Vec::with_capacity(num_cols as usize);

        for _ in 0..num_cols {
            let col = rng.random_range(0..width);
            let length = rng.random_range(4..16);
            rain_columns.push(RainDrop {
                col,
                head_row: -(rng.random_range(0..height) as f32),
                speed: rng.random_range(0.2..1.0),
                chars: make_rain_chars(&mut rng, length),
                length,
            });
        }

        EffectsState {
            rain_columns,
            frame_count: 0,
            glitch_active: false,
            glitch_timer: 0,
            width,
            height,
        }
    }

    pub fn tick(&mut self) {
        let mut rng = rand::rng();
        self.frame_count = self.frame_count.wrapping_add(1);

        for drop in &mut self.rain_columns {
            drop.head_row += drop.speed;

            // Randomly mutate a character in the trail
            if rng.random_bool(0.1) && !drop.chars.is_empty() {
                let idx = rng.random_range(0..drop.chars.len());
                drop.chars[idx] = random_rain_char(&mut rng);
            }

            // Reset when fully off screen
            if drop.head_row > (self.height as f32) + (drop.length as f32) + 5.0 {
                drop.col = rng.random_range(0..self.width);
                drop.head_row = -(rng.random_range(0..self.height.max(1)) as f32);
                drop.speed = rng.random_range(0.2..1.0);
                drop.length = rng.random_range(4..16);
                drop.chars = make_rain_chars(&mut rng, drop.length);
            }
        }

        // Randomly toggle glitch
        if self.glitch_timer > 0 {
            self.glitch_timer -= 1;
            if self.glitch_timer == 0 {
                self.glitch_active = false;
            }
        } else if rng.random_bool(0.005) {
            self.glitch_active = true;
            self.glitch_timer = rng.random_range(2..8);
        }
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        self.width = width;
        self.height = height;
    }
}

pub fn render_matrix_rain(area: Rect, buf: &mut Buffer, effects: &EffectsState) {
    for drop in &effects.rain_columns {
        let head = drop.head_row as i32;
        for (i, ch) in drop.chars.iter().enumerate() {
            let row = head - i as i32;
            if row < area.y as i32 || row >= (area.y + area.height) as i32 {
                continue;
            }
            if drop.col < area.x || drop.col >= area.x + area.width {
                continue;
            }

            // Intensity: brighter near head, dimmer toward tail
            let brightness = if i == 0 {
                255
            } else {
                let frac = 1.0 - (i as f32 / drop.length as f32);
                (frac * 120.0).max(15.0) as u8
            };

            let fg = if i == 0 {
                Color::Rgb(200, 255, 200)
            } else {
                Color::Rgb(0, brightness, 0)
            };

            let cell = &mut buf[(drop.col, row as u16)];
            // Only render rain on cells that are empty or already rain
            if cell.symbol() == " " {
                cell.set_char(*ch);
                cell.set_style(Style::default().fg(fg).bg(theme::BG));
            }
        }
    }
}

pub fn render_scanline(area: Rect, buf: &mut Buffer, frame: u64) {
    let scanline_offset = (frame / 4) % 2;
    for y in area.y..area.y + area.height {
        if (y as u64 + scanline_offset) % 2 == 0 {
            for x in area.x..area.x + area.width {
                let cell = &mut buf[(x, y)];
                if let Color::Rgb(r, g, b) = cell.fg {
                    cell.set_style(
                        Style::default()
                            .fg(Color::Rgb(
                                r.saturating_sub(10),
                                g.saturating_sub(10),
                                b.saturating_sub(10),
                            ))
                            .bg(cell.bg),
                    );
                }
            }
        }
    }
}
