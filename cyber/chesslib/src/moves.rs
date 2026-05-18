use serde::{Deserialize, Serialize};
use std::fmt;

use crate::types::{Piece, PieceKind, Square};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CastleSide {
    Kingside,
    Queenside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MoveKind {
    Normal,
    DoublePawnPush,
    EnPassant,
    Castle(CastleSide),
    Promotion(PieceKind),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    pub from: Square,
    pub to: Square,
    pub kind: MoveKind,
    pub piece: Piece,
    pub captured: Option<Piece>,
    /// Standard Algebraic Notation, populated during move generation.
    /// https://en.wikipedia.org/wiki/Portable_Game_Notation#Movetext
    pub san: String,
}

impl Move {
    pub fn new(
        from: Square,
        to: Square,
        kind: MoveKind,
        piece: Piece,
        captured: Option<Piece>,
    ) -> Self {
        Move {
            from,
            to,
            kind,
            piece,
            captured,
            san: String::new(),
        }
    }

    /// UCI long algebraic notation: "e2e4", with promotion suffix "e7e8q".
    pub fn to_uci(&self) -> String {
        let mut s = format!("{}{}", self.from.to_algebraic(), self.to.to_algebraic());
        if let MoveKind::Promotion(kind) = self.kind {
            s.push(match kind {
                PieceKind::Queen => 'q',
                PieceKind::Rook => 'r',
                PieceKind::Bishop => 'b',
                PieceKind::Knight => 'n',
                _ => unreachable!(),
            });
        }
        s
    }
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.san.is_empty() {
            write!(f, "{}", self.to_uci())
        } else {
            write!(f, "{}", self.san)
        }
    }
}
