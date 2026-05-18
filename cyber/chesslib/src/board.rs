use serde::{Deserialize, Serialize};

use crate::types::{Color, Piece, PieceKind, Square};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastlingRights {
    pub white_kingside: bool,
    pub white_queenside: bool,
    pub black_kingside: bool,
    pub black_queenside: bool,
}

impl CastlingRights {
    pub fn all() -> Self {
        CastlingRights {
            white_kingside: true,
            white_queenside: true,
            black_kingside: true,
            black_queenside: true,
        }
    }
    pub fn none() -> Self {
        CastlingRights {
            white_kingside: false,
            white_queenside: false,
            black_kingside: false,
            black_queenside: false,
        }
    }
    pub fn to_fen(&self) -> String {
        todo!("Optionally implement FEN syntax for display")
    }
    pub fn from_fen(s: &str) -> CastlingRights {
        todo!("Optionally implement FEN syntax for display")
    }
}

/// squares[rank][file], rank 0 = rank 1 (white's back rank)
pub type Squares = [[Option<Piece>; 8]; 8];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Board {
    pub squares: Squares,
    pub castling_rights: CastlingRights,
    pub en_passant_target: Option<Square>,
    pub halfmove_clock: u32,
    pub fullmove_number: u32,
}

impl Board {
    /// Creates a board with the standard starting position.
    #[rustfmt::skip]
    pub fn new() -> Self {
        let mut board = Self {
            squares: [[None; 8]; 8],
            castling_rights: CastlingRights::all(),
            en_passant_target: None,
            halfmove_clock: 0,
            fullmove_number: 1,
        };
        use PieceKind::*;
        for (file, &kind) in [Rook, Knight, Bishop, Queen, King, Bishop, Knight, Rook].iter().enumerate() {
            board.squares[0][file] = Some(Piece::new(Color::White, kind));
            board.squares[7][file] = Some(Piece::new(Color::Black, kind));
        }
        for file in 0..8 {
            board.squares[1][file] = Some(Piece::new(Color::White, Pawn));
            board.squares[6][file] = Some(Piece::new(Color::Black, Pawn));
        }
        // Recall most squares on the board are empty starting out
        board
    }
    pub fn empty() -> Self {
        Board {
            squares: <Squares as Default>::default(),
            castling_rights: CastlingRights::none(),
            en_passant_target: None,
            halfmove_clock: 0,
            fullmove_number: 1,
        }
    }
    pub fn get(&self, _sq: Square) -> Option<Piece> {
        todo!("Implement a getter on the Squre");
    }

    pub fn set(&mut self, _sq: Square, _piece: Piece) {
        todo!("Implement a setter on the Squre");
    }

    pub fn remove(&mut self, sq: Square) -> Option<Piece> {
        let piece = self.squares[sq.rank as usize][sq.file as usize];
        self.squares[sq.rank as usize][sq.file as usize] = None;
        piece
    }

    pub fn to_fen(&self, turn: Color) -> String {
        let mut fen = String::new();

        // Piece placement (from rank 8 down to rank 1)
        for rank in (0..8).rev() {
            let mut empty_count = 0;
            for file in 0..8 {
                match self.squares[rank][file] {
                    Some(piece) => {
                        if empty_count > 0 {
                            fen.push_str(&empty_count.to_string());
                            empty_count = 0;
                        }
                        fen.push(piece.to_char());
                    }
                    None => {
                        empty_count += 1;
                    }
                }
            }
            if empty_count > 0 {
                fen.push_str(&empty_count.to_string());
            }
            if rank > 0 {
                fen.push('/');
            }
        }

        // Active color
        let turn_str = match turn {
            Color::White => "w",
            Color::Black => "b",
        };

        // Castling
        let castling = self.castling_rights.to_fen();

        // En passant
        let ep = match self.en_passant_target {
            Some(sq) => sq.to_algebraic(),
            None => "-".to_string(),
        };

        format!(
            "{} {} {} {} {} {}",
            fen, turn_str, castling, ep, self.halfmove_clock, self.fullmove_number
        )
    }

    #[rustfmt::skip]
    pub fn from_fen(fen: &str) -> Result<(Board, Color), String> {
        let parts: Vec<&str> = fen.split_whitespace().collect();
        if parts.len() < 4 {
            return Err("FEN must have at least 4 fields".to_string());
        }
        let mut board = Board::empty();
        let rows: Vec<&str> = parts[0].split('/').collect();
        if rows.len() != 8 {
            return Err("FEN piece placement must have 8 ranks".to_string());
        }
        use PieceKind::*;
        for (rev_rank, row) in rows.iter().enumerate() {
            let rank = 7 - rev_rank;
            let mut file = 0usize;
            for ch in row.chars() {
                if let Some(digit) = ch.to_digit(10) {
                    file += digit as usize;
                } else {
                    let color = if ch.is_uppercase() {
                        Color::White
                    } else {
                        Color::Black
                    };
                    let kind = match ch.to_ascii_lowercase() {
                        'p' => Pawn,
                        'n' => Knight,
                        'b' => Bishop,
                        'r' => Rook,
                        'q' => Queen,
                        'k' => King,
                        _ => return Err(format!("Invalid piece character: {}", ch)),
                    };
                    if file >= 8 {
                        return Err("Too many pieces on rank".to_string());
                    }
                    board.squares[rank][file] = Some(Piece::new(color, kind));
                    file += 1;
                }
            }
        }
        let turn = match parts[1] {
            "w" => Color::White,
            "b" => Color::Black,
            _ => return Err("Invalid active color".to_string()),
        };
        board.castling_rights = CastlingRights::from_fen(parts[2]);
        board.en_passant_target = if parts[3] == "-" { None } else {
            Some(
                Square::from_algebraic(parts[3])
                    .ok_or_else(|| "Invalid en passant square".to_string())?,
            )
        };
        board.halfmove_clock  = if parts.len() > 4 { parts[4].parse().map_err(|_| "Invalid halfmove clock".to_string())?  } else { 0 };
        board.fullmove_number = if parts.len() > 5 { parts[5].parse().map_err(|_| "Invalid fullmove number".to_string())? } else { 1 };

        Ok((board, turn))
    }

    pub fn find_king(&self, color: Color) -> Option<Square> {
        for rank in 0..8u8 {
            for file in 0..8u8 {
                if let Some(piece) = self.squares[rank as usize][file as usize] {
                    if piece.color == color && piece.kind == PieceKind::King {
                        return Some(Square::new_unchecked(file, rank));
                    }
                }
            }
        }
        // None
        panic!("No valid game of chess is ever possible without both kings present on the board");
    }
}

impl Default for Board {
    fn default() -> Self {
        Board::new()
    }
}
