use chesslib::GameState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    /// Normal gameplay: typing moves, commands
    Normal,
    /// Awaiting API key paste after `login` command
    AwaitingApiKey,
}

/// REPL commands recognized alongside chess moves.
pub const REPL_COMMANDS: &[&str] = &["help", "login", "resign"];

pub struct InputState {
    pub buffer: String,
    pub cursor: usize,
    pub completions: Vec<String>,
    pub selected_completion: Option<usize>,
    pub mode: InputMode,
}

impl InputState {
    pub fn new() -> Self {
        InputState {
            buffer: String::new(),
            cursor: 0,
            completions: Vec::new(),
            selected_completion: None,
            mode: InputMode::Normal,
        }
    }

    pub fn insert_char(&mut self, c: char) {
        self.buffer.insert(self.cursor, c);
        self.cursor += c.len_utf8();
        self.selected_completion = None;
    }

    pub fn backspace(&mut self) {
        if self.cursor > 0 {
            // Find the previous char boundary
            let prev = self.buffer[..self.cursor]
                .char_indices()
                .next_back()
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.buffer.remove(prev);
            self.cursor = prev;
        }
        self.selected_completion = None;
    }

    pub fn clear(&mut self) {
        self.buffer.clear();
        self.cursor = 0;
        self.completions.clear();
        self.selected_completion = None;
    }

    /// Cycle to the next tab completion.
    pub fn tab_next(&mut self) {
        if self.completions.is_empty() {
            return;
        }
        self.selected_completion = Some(match self.selected_completion {
            None => 0,
            Some(i) => (i + 1) % self.completions.len(),
        });
    }

    /// Cycle to the previous tab completion (shift+tab).
    pub fn tab_prev(&mut self) {
        if self.completions.is_empty() {
            return;
        }
        self.selected_completion = Some(match self.selected_completion {
            None => self.completions.len().saturating_sub(1),
            Some(0) => self.completions.len().saturating_sub(1),
            Some(i) => i - 1,
        });
    }

    /// Returns the currently active text: the selected completion if any, otherwise the buffer.
    pub fn current_text(&self) -> &str {
        if let Some(idx) = self.selected_completion {
            if let Some(s) = self.completions.get(idx) {
                return s.as_str();
            }
        }
        &self.buffer
    }

    /// Update completions based on the current buffer against legal moves and REPL commands.
    pub fn update_completions(&mut self, game: &mut GameState) {
        if self.mode == InputMode::AwaitingApiKey {
            self.completions.clear();
            self.selected_completion = None;
            return;
        }

        if self.buffer.is_empty() {
            self.completions.clear();
            self.selected_completion = None;
            return;
        }

        let prefix = &self.buffer;

        // Collect matching REPL commands
        let mut completions: Vec<String> = REPL_COMMANDS
            .iter()
            .filter(|cmd| cmd.starts_with(&prefix.to_lowercase()))
            .map(|cmd| cmd.to_string())
            .collect();

        // Collect matching legal moves
        let matching_moves = game.moves_matching_prefix(prefix);
        completions.extend(matching_moves.iter().map(|m| m.san.clone()));

        self.completions = completions;

        // Reset selection if it's out of range
        if let Some(idx) = self.selected_completion {
            if idx >= self.completions.len() {
                self.selected_completion = None;
            }
        }
    }
}
