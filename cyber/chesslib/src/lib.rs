pub mod board;
pub mod game;
pub mod movegen;
pub mod moves;
pub mod types;
pub mod validation;

#[allow(unused_braces, unused_import_braces)]
pub use {
    board::{Board, CastlingRights},
    game::{GameState, GameStatus},
    movegen::{apply_move_to_board, legal_moves},
    moves::{CastleSide, Move, MoveKind},
    types::{Color, Piece, PieceKind, Square},
    validation::{is_checkmate, is_in_check, is_square_attacked, is_stalemate},
};
