#[rustfmt::skip]
#[allow(unused_import_braces)]
use {
    serde::{Deserialize, Serialize},
    crate::{
        board::Board,
        movegen::{apply_move_to_board, legal_moves},
        moves::{Move, MoveKind},
        types::{Color, PieceKind, Square},
        validation::{
            is_in_check,
            is_checkmate,
            is_stalemate,
        },
    },
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameStatus {
    Check(Color),
    Checkmate(Color),
    FlagFall(Color),
    InProgress,
    Resigned(Color),
    Stalemate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameState {
    pub board: Board,
    pub turn: Color,
    pub status: GameStatus,
    pub move_history: Vec<Move>,
    #[serde(skip)]
    cached_legal_moves: Option<Vec<Move>>,
}

impl GameState {
    pub fn new() -> Self {
        todo!("Decide how you want to newly allocate a GameState")
    }

    /// `from_fen` means convert Forsyth–Edwards Notation (FEN) is a standard notation for describing a particular board position of a chess game.
    /// The purpose of FEN is to provide all the necessary information to restart a game from a particular position.
    pub fn from_fen(fen: &str) -> Result<Self, String> {
        todo!("Useful for unit testing but not wholly required")
    }

    /// Hint: Return a borrowed view over all legal movies that the GameState can supply.
    /// Note that this is not the set of all possible moves, but only the valid ones.
    ///
    /// Taking `&mut Self` here exposes one possible place to update the previous
    /// calculation before returning the borrowed readonly vector
    pub fn legal_moves(&mut self) -> &Vec<Move> {
        todo!("Examine the move pool and recompute as needed")
    }

    pub fn make_move(&mut self, mv: &Move) -> Result<(), String> {
        todo!("Check game is still in progress or in check");
        todo!("Verify the move is for the current turn");
        todo!("Verify the move is legal, potentially handle illegal moves");
        todo!("Apply the move");
        // Update castling rights
        self.update_castling_rights(mv);

        // Update en passant target
        self.board.en_passant_target = if let MoveKind::DoublePawnPush = mv.kind {
            let ep_rank = (mv.from.rank as i8 + mv.to.rank as i8) / 2;
            Some(Square::new_unchecked(mv.from.file, ep_rank as u8))
        } else {
            None
        };

        // Update halfmove clock
        if mv.piece.kind == PieceKind::Pawn || mv.captured.is_some() {
            self.board.halfmove_clock = 0;
        } else {
            self.board.halfmove_clock += 1;
        }

        // Update fullmove number
        if self.turn == Color::Black {
            self.board.fullmove_number += 1;
        }

        // Record the move
        self.move_history.push(mv.clone());

        // Switch turn
        self.turn = self.turn.opponent();

        // Invalidate cache and recompute status
        self.cached_legal_moves = None;
        self.recompute_status();

        Ok(())
    }

    fn update_castling_rights(&mut self, mv: &Move) {
        let cr = &mut self.board.castling_rights;

        // If king moves, lose both castling rights
        if mv.piece.kind == PieceKind::King {
            match mv.piece.color {
                Color::White => {
                    cr.white_kingside = false;
                    cr.white_queenside = false;
                }
                Color::Black => {
                    cr.black_kingside = false;
                    cr.black_queenside = false;
                }
            }
        }

        // If rook moves from its starting square, lose that side's rights
        if mv.piece.kind == PieceKind::Rook {
            match (mv.piece.color, mv.from.file, mv.from.rank) {
                (Color::White, 0, 0) => cr.white_queenside = false,
                (Color::White, 7, 0) => cr.white_kingside = false,
                (Color::Black, 0, 7) => cr.black_queenside = false,
                (Color::Black, 7, 7) => cr.black_kingside = false,
                _ => {}
            }
        }

        // If a rook is captured on its starting square, lose that side's rights
        if mv.captured.is_some() {
            match (mv.to.file, mv.to.rank) {
                (0, 0) => cr.white_queenside = false,
                (7, 0) => cr.white_kingside = false,
                (0, 7) => cr.black_queenside = false,
                (7, 7) => cr.black_kingside = false,
                _ => {}
            }
        }
    }

    fn recompute_status(&mut self) {
        if is_checkmate(&self.board, self.turn) {
            // The player whose turn it is has been checkmated
            self.status = GameStatus::Checkmate(self.turn);
        } else if is_stalemate(&self.board, self.turn) {
            self.status = GameStatus::Stalemate;
        } else if is_in_check(&self.board, self.turn) {
            self.status = GameStatus::Check(self.turn);
        } else {
            self.status = GameStatus::InProgress;
        }
    }

    pub fn resign(&mut self, color: Color) {
        self.status = GameStatus::Resigned(color);
    }

    pub fn flag_fall(&mut self, color: Color) {
        self.status = GameStatus::FlagFall(color);
    }

    /// Filter legal moves whose SAN starts with the given prefix.
    /// Case-insensitive on the first character (so 'n' matches 'N' for knight).
    pub fn moves_matching_prefix(&mut self, prefix: &str) -> Vec<&Move> {
        let moves = self.legal_moves();
        if prefix.is_empty() {
            return moves.iter().collect();
        }

        moves
            .iter()
            .filter(|mv| {
                let san = &mv.san;
                if san.len() < prefix.len() {
                    return false;
                }
                // Case-insensitive comparison on first char, exact on the rest
                let san_chars: Vec<char> = san.chars().collect();
                let prefix_chars: Vec<char> = prefix.chars().collect();

                if !san_chars[0].eq_ignore_ascii_case(&prefix_chars[0]) {
                    return false;
                }
                for i in 1..prefix_chars.len() {
                    if i >= san_chars.len() || san_chars[i] != prefix_chars[i] {
                        return false;
                    }
                }
                true
            })
            .collect()
    }

    /// Return all legal moves originating from the given square.
    pub fn moves_from_square(&mut self, square: crate::types::Square) -> Vec<&Move> {
        let moves = self.legal_moves();
        moves.iter().filter(|mv| mv.from == square).collect()
    }

    /// Find the legal move from `from` to `to`. If multiple (e.g. promotion), returns the queen promotion.
    pub fn find_move_by_squares(
        &mut self,
        from: crate::types::Square,
        to: crate::types::Square,
    ) -> Option<&Move> {
        let moves = self.legal_moves();
        // Prefer queen promotion if ambiguous
        moves
            .iter()
            .filter(|mv| mv.from == from && mv.to == to)
            .max_by_key(|mv| match &mv.kind {
                MoveKind::Promotion(pk) => match pk {
                    PieceKind::Queen => 4,
                    PieceKind::Rook => 3,
                    PieceKind::Bishop => 2,
                    PieceKind::Knight => 1,
                    _ => 0,
                },
                _ => 5, // non-promotion moves preferred over all promotion variants
            })
    }

    /// Find a legal move by exact SAN match.
    pub fn find_move_by_san(&mut self, san: &str) -> Option<&Move> {
        let moves = self.legal_moves();
        moves.iter().find(|mv| mv.san == san)
    }
}

impl Default for GameState {
    fn default() -> Self {
        GameState::new()
    }
}
