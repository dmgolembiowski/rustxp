use std::time::Duration;

use chesslib::{Color, GameState, GameStatus, Move, Piece, Square};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use tokio::sync::oneshot;

use crate::opponent::OpponentClient;
use crate::clock::ChessClock;
use crate::effects::EffectsState;
use crate::input::{InputMode, InputState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    PlayerTurn,
    AwaitingOpponent,
    GameOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    System,
    Neural,
    Clock,
    Error,
}

/// Tracks the state of mouse-driven piece interaction.
#[derive(Debug, Clone)]
pub enum MouseDragState {
    /// No mouse interaction in progress.
    Idle,
    /// A piece has been clicked/selected; valid destinations are highlighted.
    Selected {
        square: Square,
        piece: Piece,
        valid_targets: Vec<Square>,
    },
    /// A piece is being dragged across the board.
    Dragging {
        from: Square,
        piece: Piece,
        valid_targets: Vec<Square>,
        /// Current mouse cursor position in terminal cells.
        cursor_col: u16,
        cursor_row: u16,
    },
}

pub struct App {
    pub game: GameState,
    pub player_color: Color,
    pub input: InputState,
    pub clock: ChessClock,
    pub opponent: Option<OpponentClient>,
    pub mode: AppMode,
    pub messages: Vec<(String, MessageKind)>,
    pub effects: EffectsState,
    pub preview_move: Option<Move>,
    pub last_move: Option<Move>,
    pub opponent_pending: Option<oneshot::Receiver<Result<String, String>>>,
    pub should_quit: bool,
    pub show_title: bool,
    /// Mouse drag-and-drop state.
    pub mouse_state: MouseDragState,
    /// The board's inner rendering rect, updated each frame by the UI.
    pub board_inner_rect: Rect,
    /// Width in terminal cells of one board square, updated each frame by the UI.
    pub tile_w: u16,
    /// Height in terminal cells of one board square, updated each frame by the UI.
    pub tile_h: u16,
}

impl App {
    pub fn new() -> Self {
        let opponent = OpponentClient::new();
        let has_opponent = opponent.is_some();

        let mut messages = Vec::new();
        messages.push((
            "Player's Neural link established...".to_string(),
            MessageKind::System,
        ));

        let mut app = App {
            game: GameState::new(),
            player_color: Color::White,
            input: InputState::new(),
            clock: ChessClock::new(Duration::from_secs(600)), // 10 minutes per side
            opponent,
            mode: AppMode::PlayerTurn,
            messages,
            effects: EffectsState::new(80, 24),
            preview_move: None,
            last_move: None,
            opponent_pending: None,
            should_quit: false,
            show_title: true,
            mouse_state: MouseDragState::Idle,
            board_inner_rect: Rect::default(),
            tile_w: 3,
            tile_h: 1,
        };

        app.clock.start(Color::White);
        app
    }

    pub fn tick(&mut self) {
        self.effects.tick();

        // Tick clock and check for flag fall
        if !matches!(self.mode, AppMode::GameOver) {
            if let Some(flagged_color) = self.clock.tick() {
                self.game.flag_fall(flagged_color);
                self.mode = AppMode::GameOver;
                self.clock.pause();
                self.push_message(
                    format!("{} ran out of time!", flagged_color),
                    MessageKind::Clock,
                );
                return;
            }
        }

        // Check for opponent response
        if let Some(ref mut rx) = self.opponent_pending {
            match rx.try_recv() {
                Ok(Ok(san)) => {
                    self.opponent_pending = None;
                    self.apply_opponent_move(&san);
                }
                Ok(Err(err)) => {
                    self.opponent_pending = None;
                    self.push_message(
                        format!("AI error: {}. Picking fallback move.", err),
                        MessageKind::Error,
                    );
                    // Fallback: first legal move
                    let legal = self.game.legal_moves();
                    if let Some(m) = legal.first() {
                        let san = m.san.clone();
                        self.apply_opponent_move(&san);
                    } else {
                        self.mode = AppMode::GameOver;
                    }
                }
                Err(oneshot::error::TryRecvError::Empty) => {
                    // Still waiting
                }
                Err(oneshot::error::TryRecvError::Closed) => {
                    self.opponent_pending = None;
                    self.push_message(
                        "AI channel closed unexpectedly.".to_string(),
                        MessageKind::Error,
                    );
                    self.mode = AppMode::PlayerTurn;
                }
            }
        }

        // Thinking indicator animation
        if matches!(self.mode, AppMode::AwaitingOpponent) && self.effects.frame_count % 30 == 0 {
            let dots = match (self.effects.frame_count / 30) % 4 {
                0 => ".",
                1 => "..",
                2 => "...",
                _ => "",
            };
            // Don't flood messages, just update the last neural message if it's a thinking indicator
            let is_thinking = self
                .messages
                .last()
                .map(|(t, k)| *k == MessageKind::Neural && t.starts_with("Processing"))
                .unwrap_or(false);
            if is_thinking {
                self.messages.pop();
            }
            self.messages.push((
                format!("Processing neural pathways{}", dots),
                MessageKind::Neural,
            ));
        }

        // Auto-dismiss title
        if self.show_title && self.effects.frame_count > 60 {
            self.show_title = false;
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        // Global quit
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        match self.mode {
            AppMode::PlayerTurn => self.handle_player_key(key),
            AppMode::AwaitingOpponent => {
                // Only Ctrl-C to quit (handled above)
            }
            AppMode::GameOver => {
                // Any key to quit
                self.should_quit = true;
            }
        }
    }

    fn handle_player_key(&mut self, key: KeyEvent) {
        match self.input.mode {
            InputMode::Normal => self.handle_normal_input(key),
            InputMode::AwaitingApiKey => self.handle_api_key_input(key),
        }
    }

    fn handle_normal_input(&mut self, key: KeyEvent) {
        // Any keyboard input clears mouse selection
        self.mouse_state = MouseDragState::Idle;

        match key.code {
            KeyCode::Char(c) => {
                self.input.insert_char(c);
                self.input.update_completions(&mut self.game);
                self.update_preview();
            }
            KeyCode::Backspace => {
                self.input.backspace();
                self.input.update_completions(&mut self.game);
                self.update_preview();
            }
            KeyCode::Tab => {
                if key.modifiers.contains(KeyModifiers::SHIFT) {
                    self.input.tab_prev();
                } else {
                    self.input.tab_next();
                }
                self.update_preview();
            }
            KeyCode::BackTab => {
                self.input.tab_prev();
                self.update_preview();
            }
            KeyCode::Enter => {
                let text = self.input.current_text().to_string();
                if text.is_empty() {
                    return;
                }

                if text.eq_ignore_ascii_case("resign") {
                    let color = self.game.turn;
                    self.game.resign(color);
                    self.clock.pause();
                    self.mode = AppMode::GameOver;
                    self.push_message(format!("{} resigns!", color), MessageKind::System);
                    self.input.clear();
                    self.preview_move = None;
                    return;
                }

                if text.eq_ignore_ascii_case("help") {
                    self.show_help();
                    self.input.clear();
                    self.preview_move = None;
                    return;
                }

                if text.eq_ignore_ascii_case("login") {
                    self.begin_login();
                    return;
                }

                self.execute_player_move(&text);
            }
            KeyCode::Esc => {
                self.input.clear();
                self.preview_move = None;
            }
            _ => {}
        }
    }

    fn handle_api_key_input(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char(c) => {
                self.input.insert_char(c);
            }
            KeyCode::Backspace => {
                self.input.backspace();
            }
            KeyCode::Enter => {
                let key_text = self.input.buffer.trim().to_string();
                self.input.clear();
                self.input.mode = InputMode::Normal;

                if key_text.is_empty() {
                    self.push_message("Login cancelled.".to_string(), MessageKind::System);
                    return;
                }

                match OpponentClient::from_key(key_text) {
                    Some(client) => {
                        self.opponent = Some(client);
                        self.push_message(
                            "API key accepted. Opponent AI opponent connected!".to_string(),
                            MessageKind::Neural,
                        );
                        self.push_message(
                            "You play WHITE. Opponent plays BLACK.".to_string(),
                            MessageKind::System,
                        );
                        // If it's already Opponent's turn (Black), trigger a move
                        if self.game.turn == self.player_color.opponent()
                            && matches!(
                                self.game.status,
                                GameStatus::InProgress | GameStatus::Check(_)
                            )
                        {
                            self.spawn_opponent_request();
                        }
                    }
                    None => {
                        self.push_message(
                            "Invalid API key (empty). Try again with 'login'.".to_string(),
                            MessageKind::Error,
                        );
                    }
                }
            }
            KeyCode::Esc => {
                self.input.clear();
                self.input.mode = InputMode::Normal;
                self.push_message("Login cancelled.".to_string(), MessageKind::System);
            }
            _ => {}
        }
    }

    /// Convert terminal (col, row) to a board Square, if the position is within the board grid.
    fn terminal_to_square(&self, col: u16, row: u16) -> Option<Square> {
        let r = self.board_inner_rect;
        if r.width == 0 || r.height == 0 {
            return None;
        }
        // Board squares start at (r.x + 3, r.y + 1).
        let board_x_start = r.x + 3;
        let board_y_start = r.y + 1;
        let tile_w = self.tile_w.max(1);
        let tile_h = self.tile_h.max(1);

        if col < board_x_start || row < board_y_start {
            return None;
        }

        let rel_col = col - board_x_start;
        let rel_row = row - board_y_start;

        let file = rel_col / tile_w;
        let display_row = rel_row / tile_h;

        if file >= 8 || display_row >= 8 {
            return None;
        }

        let rank = 7 - display_row as u8;
        Some(Square::new_unchecked(file as u8, rank))
    }

    pub fn handle_mouse(&mut self, event: MouseEvent) {
        if !matches!(self.mode, AppMode::PlayerTurn) {
            return;
        }

        match event.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let sq = self.terminal_to_square(event.column, event.row);

                match (&self.mouse_state, sq) {
                    // Click on a square while a piece is already selected → try to move there
                    (
                        MouseDragState::Selected {
                            square: from,
                            valid_targets,
                            ..
                        },
                        Some(target),
                    ) if valid_targets.contains(&target) => {
                        let from = *from;
                        self.execute_mouse_move(from, target);
                    }
                    // Click on a different own piece while selected → re-select
                    (_, Some(sq)) => {
                        self.try_select_piece(sq, event.column, event.row);
                    }
                    // Click outside the board → deselect
                    (_, None) => {
                        self.mouse_state = MouseDragState::Idle;
                    }
                }
            }

            MouseEventKind::Drag(MouseButton::Left) => {
                match &self.mouse_state {
                    MouseDragState::Selected {
                        square,
                        piece,
                        valid_targets,
                    } => {
                        // Transition from selected to dragging
                        let from = *square;
                        let piece = *piece;
                        let targets = valid_targets.clone();
                        self.mouse_state = MouseDragState::Dragging {
                            from,
                            piece,
                            valid_targets: targets,
                            cursor_col: event.column,
                            cursor_row: event.row,
                        };
                    }
                    MouseDragState::Dragging {
                        from,
                        piece,
                        valid_targets,
                        ..
                    } => {
                        // Update cursor position
                        let from = *from;
                        let piece = *piece;
                        let targets = valid_targets.clone();
                        self.mouse_state = MouseDragState::Dragging {
                            from,
                            piece,
                            valid_targets: targets,
                            cursor_col: event.column,
                            cursor_row: event.row,
                        };
                    }
                    MouseDragState::Idle => {
                        // Started dragging without a prior click on a piece — try to select
                        if let Some(sq) = self.terminal_to_square(event.column, event.row) {
                            self.try_select_piece(sq, event.column, event.row);
                        }
                    }
                }
            }

            MouseEventKind::Up(MouseButton::Left) => {
                match &self.mouse_state {
                    MouseDragState::Dragging {
                        from,
                        valid_targets,
                        ..
                    } => {
                        let from = *from;
                        let targets = valid_targets.clone();
                        if let Some(target) = self.terminal_to_square(event.column, event.row) {
                            if targets.contains(&target) {
                                self.execute_mouse_move(from, target);
                            } else {
                                // Dropped on invalid square → revert to selected
                                self.mouse_state = MouseDragState::Idle;
                            }
                        } else {
                            self.mouse_state = MouseDragState::Idle;
                        }
                    }
                    _ => {
                        // Mouse up without drag — selection click already handled in Down
                    }
                }
            }

            _ => {}
        }
    }

    fn try_select_piece(&mut self, sq: Square, _col: u16, _row: u16) {
        if let Some(piece) = self.game.board.get(sq) {
            // Only allow selecting pieces of the current turn's color
            if piece.color == self.game.turn {
                let targets: Vec<Square> = self
                    .game
                    .moves_from_square(sq)
                    .iter()
                    .map(|m| m.to)
                    .collect();

                if targets.is_empty() {
                    // Piece has no legal moves
                    self.mouse_state = MouseDragState::Idle;
                    return;
                }

                self.mouse_state = MouseDragState::Selected {
                    square: sq,
                    piece,
                    valid_targets: targets,
                };
                // Also clear any keyboard preview
                self.preview_move = None;
                return;
            }
        }
        // Clicked on empty or opponent's piece with nothing selected
        self.mouse_state = MouseDragState::Idle;
    }

    fn execute_mouse_move(&mut self, from: Square, to: Square) {
        self.mouse_state = MouseDragState::Idle;

        if let Some(mv) = self.game.find_move_by_squares(from, to) {
            let san = mv.san.clone();
            self.execute_player_move(&san);
        }
    }

    fn show_help(&mut self) {
        self.push_message("--- COMMAND REFERENCE ---".to_string(), MessageKind::System);
        self.push_message(
            "Moves:  e4, Nf3, Bxe5, O-O, O-O-O, e8=Q".to_string(),
            MessageKind::System,
        );
        self.push_message(
            "Tab:    cycle through matching moves".to_string(),
            MessageKind::System,
        );
        self.push_message("resign: concede the game".to_string(), MessageKind::System);
        self.push_message(
            "login:  authenticate with Opponent API".to_string(),
            MessageKind::System,
        );
        self.push_message("help:   show this message".to_string(), MessageKind::System);
        self.push_message(
            "Esc:    clear input  Ctrl-C: quit".to_string(),
            MessageKind::System,
        );
    }

    fn begin_login(&mut self) {
        if self.opponent.is_some() {
            self.push_message(
                "Already connected to Opponent AI. Use the current session.".to_string(),
                MessageKind::Neural,
            );
            self.input.clear();
            return;
        }

        self.push_message(
            "Opening Anthropic console in browser...".to_string(),
            MessageKind::System,
        );

        // Spawn browser to the API keys page
        let url = "https://console.anthropic.com/settings/keys";
        let _ = open_browser(url);

        self.push_message(
            "Paste your API key below and press Enter (Esc to cancel):".to_string(),
            MessageKind::System,
        );

        self.input.clear();
        self.input.mode = InputMode::AwaitingApiKey;
    }

    fn update_preview(&mut self) {
        let text = self.input.current_text().to_string();
        if text.is_empty() {
            self.preview_move = None;
            return;
        }
        self.preview_move = self.game.find_move_by_san(&text).cloned();
    }

    pub fn execute_player_move(&mut self, san: &str) {
        let san = san.to_string();
        match self.game.find_move_by_san(&san) {
            Some(m) => {
                let m = m.clone();
                match self.game.make_move(&m) {
                    Ok(()) => {
                        self.push_message(
                            format!("{} plays {}", m.piece.color, san),
                            MessageKind::System,
                        );
                        self.last_move = Some(m);
                        self.preview_move = None;
                        self.input.clear();
                        self.clock.switch();

                        // Check game status
                        if self.check_game_over() {
                            return;
                        }

                        // If Opponent is the opponent and it's Opponent's turn
                        if self.opponent.is_some() && self.game.turn == self.player_color.opponent() {
                            self.spawn_opponent_request();
                        }
                    }
                    Err(e) => {
                        self.push_message(format!("Move error: {}", e), MessageKind::Error);
                    }
                }
            }
            None => {
                self.push_message(
                    format!("'{}' is not a valid move.", san),
                    MessageKind::Error,
                );
            }
        }
    }

    fn check_game_over(&mut self) -> bool {
        match self.game.status {
            GameStatus::Checkmate(color) => {
                self.mode = AppMode::GameOver;
                self.clock.pause();
                self.push_message(
                    format!("CHECKMATE! {} wins!", color.opponent()),
                    MessageKind::System,
                );
                true
            }
            GameStatus::Stalemate => {
                self.mode = AppMode::GameOver;
                self.clock.pause();
                self.push_message("STALEMATE! Game drawn.".to_string(), MessageKind::System);
                true
            }
            GameStatus::Resigned(color) => {
                self.mode = AppMode::GameOver;
                self.clock.pause();
                self.push_message(
                    format!("{} resigned. {} wins!", color, color.opponent()),
                    MessageKind::System,
                );
                true
            }
            GameStatus::FlagFall(color) => {
                self.mode = AppMode::GameOver;
                self.clock.pause();
                self.push_message(
                    format!("{} flagged! {} wins on time!", color, color.opponent()),
                    MessageKind::System,
                );
                true
            }
            GameStatus::Check(color) => {
                self.push_message(format!("{} is in CHECK!", color), MessageKind::System);
                false
            }
            GameStatus::InProgress => false,
        }
    }

    pub fn spawn_opponent_request(&mut self) {
        self.mode = AppMode::AwaitingOpponent;
        self.push_message(
            "Querying neural network...".to_string(),
            MessageKind::Neural,
        );

        let mut game_clone = self.game.clone();

        // We need to use the OpponentClient. Since it's not Clone, we'll reconstruct it.
        let (tx, rx) = oneshot::channel();
        self.opponent_pending = Some(rx);

        // Reconstruct a client for the async task
        let client = OpponentClient::new();
        tokio::spawn(async move {
            match client {
                Some(c) => {
                    let result = c.get_move(&mut game_clone).await;
                    let _ = tx.send(result);
                }
                None => {
                    let _ = tx.send(Err("No API key available".to_string()));
                }
            }
        });
    }

    pub fn apply_opponent_move(&mut self, san: &str) {
        match self.game.find_move_by_san(san) {
            Some(m) => {
                let m = m.clone();
                match self.game.make_move(&m) {
                    Ok(()) => {
                        self.push_message(format!("Opponent plays {}", san), MessageKind::Neural);
                        self.last_move = Some(m);
                        self.clock.switch();

                        if !self.check_game_over() {
                            self.mode = AppMode::PlayerTurn;
                        }
                    }
                    Err(e) => {
                        self.push_message(format!("Opponent move error: {}", e), MessageKind::Error);
                        self.mode = AppMode::PlayerTurn;
                    }
                }
            }
            None => {
                self.push_message(
                    format!("Opponent returned invalid move: '{}'", san),
                    MessageKind::Error,
                );
                self.mode = AppMode::PlayerTurn;
            }
        }
    }

    pub fn push_message(&mut self, text: String, kind: MessageKind) {
        self.messages.push((text, kind));
        // Keep message log bounded
        if self.messages.len() > 100 {
            self.messages.remove(0);
        }
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        self.effects.resize(width, height);
    }
}

/// Open a URL in the user's default browser. Works across Linux, macOS, and Windows.
fn open_browser(url: &str) -> Result<(), std::io::Error> {
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open").arg(url).spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(url).spawn()?;
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", url])
            .spawn()?;
    }
    Ok(())
}
