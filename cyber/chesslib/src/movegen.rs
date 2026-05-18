use crate::board::Board;
use crate::moves::{CastleSide, Move, MoveKind};
use crate::types::{Color, Piece, PieceKind, Square};
use crate::validation::{is_in_check, is_square_attacked};

pub fn legal_moves(board: &Board, color: Color) -> Vec<Move> {
    let pseudo = generate_pseudo_legal_moves(board, color);

    let mut legal: Vec<Move> = pseudo
        .into_iter()
        .filter(|mv| {
            let mut test_board = board.clone();
            apply_move_to_board(&mut test_board, mv);
            !is_in_check(&test_board, color)
        })
        .collect();

    // Compute SAN for each move, handling disambiguation
    // https://en.wikipedia.org/wiki/Portable_Game_Notation#Movetext
    compute_san_for_moves(board, &mut legal);

    legal
}

pub fn apply_move_to_board(board: &mut Board, mv: &Move) {
    todo!("Apply the move changes to the board state");
}

fn generate_pseudo_legal_moves(board: &Board, color: Color) -> Vec<Move> {
    let mut moves = Vec::with_capacity(64);
    use PieceKind::*;
    for rank in 0..8u8 {
        for file in 0..8u8 {
            let sq = Square::new_unchecked(file, rank);
            if let Some(piece) = board.get(sq) {
                if piece.color == color {
                    match piece.kind {
                        Pawn => gen_pawn_moves(board, sq, piece, &mut moves),
                        Knight => gen_knight_moves(board, sq, piece, &mut moves),
                        Bishop => gen_bishop_moves(board, sq, piece, &mut moves),
                        Rook => gen_rook_moves(board, sq, piece, &mut moves),
                        Queen => gen_queen_moves(board, sq, piece, &mut moves),
                        King => gen_king_moves(board, sq, piece, &mut moves),
                    }
                }
            }
        }
    }

    moves
}

// TODO: Possibly turn this into a queryable call that performs a dry-run, and serialize the result
// to send over the wire, maybe?
#[rustfmt::skip]
fn gen_pawn_moves(board: &Board, from: Square, piece: Piece, moves: &mut Vec<Move>) {
    use PieceKind::*;
    use Color::*;
    
    let color = piece.color;
    
    let (dir, start_rank, promo_rank): (i8, u8, u8) = {
        (
            match color { White => 1, Black => -1 }, 
            match color { White => 1, Black => 6  },
            match color { White => 7, Black => 0  },
        )
    };

    let forward_rank = from.rank as i8 + dir;
    if forward_rank < 0 || forward_rank > 7 {
        // TODO: Reconsider if this is better as a panic?
        return;
    }
    let forward_rank = forward_rank as u8;
    // No validity checks
    let forward_sq = Square::new_unchecked(from.file, forward_rank);
    if board.get(forward_sq).is_none() {
        if forward_rank == promo_rank {
            for &promo in &[Queen, Rook, Bishop, Knight] {
                moves.push(Move::new(from, forward_sq, MoveKind::Promotion(promo), piece, None));
            }
        }
        else {
            moves.push(Move::new(from, forward_sq, MoveKind::Normal, piece, None));

            // Double movement since first time for the pawn
            if from.rank == start_rank {
                let double_rank = (from.rank as i8 + 2 * dir) as u8;
                let double_seq = Square::new_unchecked(from.file, double_rank);
                if board.get(double_seq).is_none() {
                    moves.push(Move::new(from, double_seq, MoveKind::DoublePawnPush, piece, None));
                }
            }
        }
    }

    // Captures and handles en passant
    for &df in &[-1i8, 1i8] {
        let cap_file = from.file as i8 + df;
        if cap_file < 0 || cap_file > 7 {
            continue;
        }
        let cap_sq = Square::new_unchecked(cap_file as u8, forward_rank);
        if let Some(target) = board.get(cap_sq) {
            if target.color != color {
                if forward_rank == promo_rank {
                    for &promo in &[Queen, Rook, Bishop, Knight] {
                        moves.push(Move::new(from, cap_sq, MoveKind::Promotion(promo), piece, None));
                    }
                } else {
                    moves.push(Move::new(from, cap_sq, MoveKind::Normal, piece, Some(target)));
                }
            }
        }

        // En passant
        if let Some(ep) = board.en_passant_target {
            if cap_sq == ep {
                // The captured pawn is on (cap_file, from.rank)
                let captured_pawn = board.get(Square::new_unchecked(cap_file as u8, from.rank));
                moves.push(Move::new(
                    from,
                    cap_sq,
                    MoveKind::EnPassant,
                    piece,
                    captured_pawn,
                ));
            }
        }
    }
}

#[allow(unreachable_code)]
fn gen_knight_moves(board: &Board, from: Square, piece: Piece, moves: &mut Vec<Move>) {
    type Offsets = [(i8, i8); 8];

    let offsets: Offsets =
        todo!("Generate all front and rear L-shaped combinations of knight movements");

    todo!("Iterate over these combinations to create a square that the board checks to be traversable or impassable");
}

/* Uncomment if you want to use it for rooks, queens, bishops, ...
fn gen_sliding_moves(
    board: &Board,
    from: Square,
    piece: Piece,
    directions: &[(i8, i8)],
    moves: &mut Vec<Move>,
) {
    for (df, dr) in directions {
        let mut f = from.file as i8 + df;
        let mut r = from.rank as i8 + dr;
        while f >= 0 && f < 8 && r >= 0 && r < 8 {
            let to = Square::new_unchecked(f as u8, r as u8);
            match board.get(to) {
                None => {
                    moves.push(Move::new(from, to, MoveKind::Normal, piece, None));
                }
                Some(target) => {
                    if target.color != piece.color {
                        moves.push(Move::new(from, to, MoveKind::Normal, piece, Some(target)));
                    }
                    break;
                }
            }
            f += df;
            r += dr;
        }
    }
}
*/

fn gen_bishop_moves(board: &Board, from: Square, piece: Piece, moves: &mut Vec<Move>) {
    todo!("..")
}

fn gen_rook_moves(board: &Board, from: Square, piece: Piece, moves: &mut Vec<Move>) {
    todo!("..")
}

fn gen_queen_moves(board: &Board, from: Square, piece: Piece, moves: &mut Vec<Move>) {
    todo!("..")
}

fn gen_king_moves(board: &Board, from: Square, piece: Piece, moves: &mut Vec<Move>) {
    todo!("Expect pain here")
}

#[rustfmt::skip]
#[allow(unreachable_code)]
fn compute_san_for_moves(board: &Board, moves: &mut Vec<Move>) {
    let len = moves.len();
    let mut sans: Vec<String> = Vec::with_capacity(len);
    for i in 0..len {
        let mv = &moves[i];
        let san = match mv.kind {
            MoveKind::Castle(CastleSide::Kingside) => "O-O".to_string(),
            MoveKind::Castle(CastleSide::Queenside) => "O-O-O".to_string(),
            _ => {
                let mut s = String::new();

                if mv.piece.kind == PieceKind::Pawn {
                    if mv.captured.is_some() {
                        s.push(mv.from.file_char());
                        s.push('x');
                    }
                    s.push_str(&mv.to.to_algebraic());
                    if let MoveKind::Promotion(promo) = mv.kind {
                        s.push('=');
                        s.push(promo.to_char());
                    }
                } else {
                    s.push(mv.piece.kind.to_char());
                    let needs_disambig = needs_disambiguation(moves, i);
                    if needs_disambig.file {
                        s.push(mv.from.file_char());
                    }
                    if needs_disambig.rank {
                        s.push(mv.from.rank_char());
                    }
                    if mv.captured.is_some() {
                        s.push('x');
                    }
                    s.push_str(&mv.to.to_algebraic());
                }

                s
            }
        };
        sans.push(san);
    }

    // TODO: Maybe unit test this second pass: add check/checkmate suffixes
    for i in 0..len {
        let mv = &moves[i];
        let mut test_board = board.clone();
        apply_move_to_board(&mut test_board, mv);
        let opponent = mv.piece.color.opponent();
        if is_in_check(&test_board, opponent) {
            // Check checkmate
            let opp_moves = generate_pseudo_legal_filtered(&test_board, opponent);
            if opp_moves {
                sans[i].push('#');
            } else {
                sans[i].push('+');
            }
        }
    }
    for (i, mv) in moves.iter_mut().enumerate() {
        mv.san = sans[i].clone();
    }
}

/// Returns true if the opponent has NO legal moves (i.e. checkmate).
fn generate_pseudo_legal_filtered(board: &Board, color: Color) -> bool {
    use crate::types::PieceKind::*;
    for rank in 0..8u8 {
        for file in 0..8u8 {
            let sq = Square::new_unchecked(file, rank);
            if let Some(piece) = board.get(sq) {
                if piece.color == color {
                    let mut piece_moves = Vec::new();
                    match piece.kind {
                        Pawn => gen_pawn_moves(board, sq, piece, &mut piece_moves),
                        Knight => gen_knight_moves(board, sq, piece, &mut piece_moves),
                        Bishop => gen_bishop_moves(board, sq, piece, &mut piece_moves),
                        Rook => gen_rook_moves(board, sq, piece, &mut piece_moves),
                        Queen => gen_queen_moves(board, sq, piece, &mut piece_moves),
                        King => gen_king_moves(board, sq, piece, &mut piece_moves),
                    }
                    for mv in &piece_moves {
                        let mut test = board.clone();
                        apply_move_to_board(&mut test, mv);
                        if !is_in_check(&test, color) {
                            return false; // found a legal move, not checkmate
                        }
                    }
                }
            }
        }
    }
    true // no legal moves = checkmate
}

#[doc(hidden)]
struct DisambigInfo {
    file: bool,
    rank: bool,
}

#[doc(hidden)]
fn needs_disambiguation(moves: &[Move], idx: usize) -> DisambigInfo {
    let mv = &moves[idx];
    let kind = mv.piece.kind;
    let to = mv.to;
    let from = mv.from;

    use PieceKind::*;
    if kind == Pawn || kind == King {
        return DisambigInfo {
            file: false,
            rank: false,
        };
    }
    let mut same_piece_same_dest = Vec::new();
    for (i, other) in moves.iter().enumerate() {
        if i != idx && other.piece.kind == kind && other.to == to {
            same_piece_same_dest.push(other.from);
        }
    }
    if same_piece_same_dest.len() < 1 {
        return DisambigInfo {
            file: false,
            rank: false,
        };
    }

    let same_file = same_piece_same_dest.iter().any(|s| s.file == from.file);
    let same_rank = same_piece_same_dest.iter().any(|s| s.rank == from.rank);

    if !same_file {
        DisambigInfo {
            file: true,
            rank: false,
        }
    } else if !same_rank {
        DisambigInfo {
            file: false,
            rank: true,
        }
    } else {
        DisambigInfo {
            file: true,
            rank: true,
        }
    }
}
