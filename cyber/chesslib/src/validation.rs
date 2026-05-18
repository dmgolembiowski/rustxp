#[rustfmt::skip]
#[allow(unused_import_braces)]
use {
    crate::{
        board::Board,
        movegen::legal_moves,
        types::{
            Color,
            // PieceKind,
            Square,
        }
    }
};

/// Check if a square is attacked by any piece of the given color.
pub fn is_square_attacked(board: &Board, square: Square, by_color: Color) -> bool {
    todo!("Expect lots of pain");
}

/// Check if the given color's king is in check.
pub fn is_in_check(board: &Board, color: Color) -> bool {
    if let Some(king_sq) = board.find_king(color) {
        is_square_attacked(board, king_sq, color.opponent())
    } else {
        false
    }
}

/// Check if the given color is in checkmate (in check with no legal moves).
pub fn is_checkmate(board: &Board, color: Color) -> bool {
    is_in_check(board, color) && legal_moves(board, color).is_empty()
}

/// Check if the given color is in stalemate (not in check, no legal moves).
pub fn is_stalemate(board: &Board, color: Color) -> bool {
    !is_in_check(board, color) && legal_moves(board, color).is_empty()
}
