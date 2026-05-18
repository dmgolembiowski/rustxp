use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};

use chesslib::{Color, Square};

use chesslib::Piece;

use crate::app::{App, AppMode, MessageKind, MouseDragState};
use crate::clock::ChessClock;
use crate::effects;
use crate::input::InputMode;
use crate::theme;

pub fn render(app: &mut App, frame: &mut Frame) {
    let size = frame.area();
    let bg_style = Style::default().bg(theme::BG).fg(theme::NEON_GREEN);
    let buf = frame.buffer_mut();
    for y in size.y..size.y + size.height {
        for x in size.x..size.x + size.width {
            buf[(x, y)].set_style(bg_style);
        }
    }
    let main_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(5),
            Constraint::Length(3),
        ])
        .split(size);
    let (tile_w, tile_h) = compute_tile_size(main_layout[1]);
    app.tile_w = tile_w;
    app.tile_h = tile_h;
    let board_col_width = board_column_width(tile_w, main_layout[1].width);

    let body_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(board_col_width), Constraint::Min(20)])
        .split(main_layout[1]);
    let board_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER));
    app.board_inner_rect = board_block.inner(body_chunks[0]);

    render_header(app, frame, main_layout[0]);
    render_body(app, frame, main_layout[1], board_col_width);
    render_console(app, frame, main_layout[2]);
    render_input(app, frame, main_layout[3]);
}

#[rustfmt::skip]
fn compute_tile_size(area: Rect) -> (u16, u16) {
    const MIN_SIDEBAR: u16 = 24;
    const LABEL_PAD_W: u16 = 5;
    const LABEL_PAD_H: u16 = 2;
    const BORDER: u16 = 2;

    let avail_w              = area.width.saturating_sub(MIN_SIDEBAR + BORDER);
    let max_tile_w_by_width  = avail_w.saturating_sub(LABEL_PAD_W) / 8;
    let avail_h              = area.height.saturating_sub(BORDER);
    let max_tile_h_by_height = avail_h.saturating_sub(LABEL_PAD_H) / 8;
    let s_by_width           = max_tile_w_by_width / 3;
    let s_by_height          = max_tile_h_by_height;
    let scale                = s_by_width.min(s_by_height).max(1);

    (3 * scale, scale)
}

fn board_column_width(tile_w: u16, _body_width: u16) -> u16 {
    const LABEL_PAD_W: u16 = 5;
    const BORDER: u16 = 2;
    8 * tile_w + LABEL_PAD_W + BORDER
}

fn render_header(app: &App, frame: &mut Frame, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(30), Constraint::Length(28)])
        .split(area);

    let title_line = Line::from(vec![
        Span::styled(" \u{2554}\u{2550}", Style::default().fg(theme::BORDER)),
        Span::styled(
            "CYBERCHESS",
            Style::default()
                .fg(theme::NEON_GREEN)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "\u{2550}v0.1\u{2550}\u{2557} ",
            Style::default().fg(theme::BORDER),
        ),
        Span::styled(
            match app.mode {
                AppMode::PlayerTurn => "YOUR TURN",
                AppMode::AwaitingOpponent => "NEURAL-CONN THINKING...",
                AppMode::GameOver => "GAME OVER",
            },
            Style::default().fg(theme::NEON_CYAN),
        ),
    ]);

    let mode_info = if app.opponent.is_some() {
        "vs NETWORKED OPPONENT"
    } else {
        "LOCAL 2P"
    };

    let turn_info = format!("  Turn: {}", app.game.turn);
    let subtitle = Line::from(vec![
        Span::styled(" \u{2551} ", Style::default().fg(theme::BORDER)),
        Span::styled(mode_info, Style::default().fg(theme::TEXT_DIM)),
        Span::styled(turn_info, Style::default().fg(theme::TEXT_DIM)),
    ]);

    let title_para = Paragraph::new(vec![title_line, subtitle]);
    frame.render_widget(title_para, chunks[0]);

    render_clocks(app, frame, chunks[1]);
}

#[rustfmt::skip]
fn render_clocks(app: &App, frame: &mut Frame, area: Rect) {
    let white_time = app.clock.remaining(Color::White);
    let black_time = app.clock.remaining(Color::Black);
    let white_str = ChessClock::format_time(white_time);
    let black_str = ChessClock::format_time(black_time);
    let active = app.clock.active_color();

    let low_threshold = std::time::Duration::from_secs(30);
    let flash = app.effects.frame_count % 20 < 10;

    use theme::*;

    let white_fg = {
        if white_time < low_threshold && flash { CLOCK_LOW }
        else if active == Some(Color::White) { NEON_GREEN }
        else { TEXT_DIM }
    };
    let black_fg = {
        if black_time < low_threshold && flash { CLOCK_LOW }
        else if active == Some(Color::Black) { NEON_MAGENTA }
        else { TEXT_DIM }
    };
    let white_mod = {
        if active == Some(Color::White) { Modifier::BOLD }
        else { Modifier::empty() }
    };

    let black_mod = {
        if active == Some(Color::Black) { Modifier::BOLD }
        else { Modifier::empty() }
    };

    let line1 = Line::from(vec![
        Span::styled(
            format!(" [W {}]", white_str),
            Style::default().fg(white_fg).add_modifier(white_mod),
        ),
        Span::raw(" "),
        Span::styled(
            format!("[B {}]", black_str),
            Style::default().fg(black_fg).add_modifier(black_mod),
        ),
    ]);

    let clock_para = Paragraph::new(vec![Line::raw(""), line1]);
    frame.render_widget(clock_para, area);
}

fn render_body(app: &App, frame: &mut Frame, area: Rect, board_col_width: u16) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(board_col_width), Constraint::Min(20)])
        .split(area);

    render_board(app, frame, chunks[0]);
    render_sidebar(app, frame, chunks[1]);
}

fn render_board(app: &App, frame: &mut Frame, area: Rect) {
    let board_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER))
        .title(Span::styled(
            " GRID ",
            Style::default().fg(theme::NEON_CYAN),
        ));

    let inner = board_block.inner(area);
    frame.render_widget(board_block, area);

    let tile_w = app.tile_w.max(1);
    let tile_h = app.tile_h.max(1);
    let needed_w = 8 * tile_w + 5;
    let needed_h = 8 * tile_h + 2;

    if inner.height < needed_h || inner.width < needed_w {
        let msg =
            Paragraph::new("Terminal too small").style(Style::default().fg(theme::DANGER_RED));
        frame.render_widget(msg, inner);
        return;
    }

    let term_area = frame.area();
    let buf = frame.buffer_mut();

    let last_from = app.last_move.as_ref().map(|m| m.from);
    let last_to = app.last_move.as_ref().map(|m| m.to);
    let preview_from = app.preview_move.as_ref().map(|m| m.from);
    let preview_to = app.preview_move.as_ref().map(|m| m.to);

    let (mouse_source, mouse_valid_targets, drag_piece, drag_cursor): (
        Option<Square>,
        &[Square],
        Option<Piece>,
        Option<(u16, u16)>,
    ) = match &app.mouse_state {
        MouseDragState::Idle => (None, &[], None, None),
        MouseDragState::Selected {
            square,
            valid_targets,
            ..
        } => (Some(*square), valid_targets.as_slice(), None, None),
        MouseDragState::Dragging {
            from,
            piece,
            valid_targets,
            cursor_col,
            cursor_row,
        } => (
            Some(*from),
            valid_targets.as_slice(),
            Some(*piece),
            Some((*cursor_col, *cursor_row)),
        ),
    };

    let file_labels_y = inner.y;
    let file_start_x = inner.x + 3;
    let file_chars = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'];
    let file_label_offset = tile_w / 2;
    for (i, ch) in file_chars.iter().enumerate() {
        let x = file_start_x + (i as u16) * tile_w + file_label_offset;
        if x < inner.x + inner.width {
            buf[(x, file_labels_y)].set_char(*ch);
            buf[(x, file_labels_y)].set_style(Style::default().fg(theme::TEXT_DIM).bg(theme::BG));
        }
    }
    for display_row in 0..8u16 {
        let rank = 7 - display_row as u8;
        let y_top = inner.y + 1 + display_row * tile_h;
        let y_center = y_top + tile_h / 2;

        if y_top + tile_h > inner.y + inner.height {
            break;
        }
        let rank_char = (b'1' + rank) as char;
        let label_x = inner.x;
        if label_x + 1 < inner.x + inner.width {
            for dy in 0..tile_h {
                let yy = y_top + dy;
                buf[(label_x, yy)].set_char(' ');
                buf[(label_x, yy)].set_style(Style::default().bg(theme::BG));
                buf[(label_x + 1, yy)].set_char(' ');
                buf[(label_x + 1, yy)].set_style(Style::default().bg(theme::BG));
            }
            buf[(label_x, y_center)].set_char(rank_char);
            buf[(label_x, y_center)].set_style(Style::default().fg(theme::TEXT_DIM).bg(theme::BG));
        }

        for file in 0..8u8 {
            let sq = Square::new_unchecked(file, rank);
            let is_light = (file + rank) % 2 == 1;
            let mut bg = if is_light {
                theme::LIGHT_SQUARE
            } else {
                theme::DARK_SQUARE
            };

            if last_from == Some(sq) {
                bg = theme::HIGHLIGHT_FROM;
            } else if last_to == Some(sq) {
                bg = theme::HIGHLIGHT_TO;
            }
            if preview_from == Some(sq) {
                bg = theme::PREVIEW_FROM;
            } else if preview_to == Some(sq) {
                bg = theme::PREVIEW_TO;
            }
            if mouse_source == Some(sq) {
                bg = theme::SELECTED_SQUARE;
            }
            let is_valid_target = mouse_valid_targets.contains(&sq);
            if is_valid_target {
                let has_piece = app.game.board.get(sq).is_some();
                bg = if has_piece {
                    theme::VALID_TARGET_CAPTURE
                } else {
                    theme::VALID_TARGET
                };
            }
            let sx = inner.x + 3 + (file as u16) * tile_w;
            if sx + tile_w > inner.x + inner.width {
                continue;
            }
            for dy in 0..tile_h {
                let yy = y_top + dy;
                for dx in 0..tile_w {
                    let xx = sx + dx;
                    if xx < inner.x + inner.width {
                        buf[(xx, yy)].set_char(' ');
                        buf[(xx, yy)].set_style(Style::default().bg(bg));
                    }
                }
            }

            let piece_x = sx + tile_w / 2;
            let piece_y = y_center;

            // If dragging and this is the source square, hide the piece here
            let is_drag_source = drag_piece.is_some() && mouse_source == Some(sq);

            if !is_drag_source {
                // Place piece character in center
                if let Some(piece) = app.game.board.get(sq) {
                    let ch = piece.to_unicode();
                    let fg = match piece.color {
                        Color::White => theme::WHITE_PIECE,
                        Color::Black => theme::BLACK_PIECE,
                    };
                    buf[(piece_x, piece_y)].set_char(ch);
                    buf[(piece_x, piece_y)].set_style(Style::default().fg(fg).bg(bg));
                }
            }

            // Valid target dot indicator (for empty target squares)
            if is_valid_target && app.game.board.get(sq).is_none() && !is_drag_source {
                buf[(piece_x, piece_y)].set_char('\u{2022}'); // bullet dot
                buf[(piece_x, piece_y)].set_style(Style::default().fg(theme::NEON_CYAN).bg(bg));
            }

            // Ghost piece for keyboard preview
            if preview_to == Some(sq) {
                if let Some(ref pmove) = app.preview_move {
                    let ch = pmove.piece.to_unicode();
                    buf[(piece_x, piece_y)].set_char(ch);
                    buf[(piece_x, piece_y)]
                        .set_style(Style::default().fg(theme::GHOST_CYAN).bg(bg));
                }
            }
        }
        let right_x = inner.x + 3 + 8 * tile_w;
        if right_x + 1 < inner.x + inner.width {
            for dy in 0..tile_h {
                let yy = y_top + dy;
                buf[(right_x, yy)].set_char(' ');
                buf[(right_x, yy)].set_style(Style::default().bg(theme::BG));
                buf[(right_x + 1, yy)].set_char(' ');
                buf[(right_x + 1, yy)].set_style(Style::default().bg(theme::BG));
            }
            buf[(right_x + 1, y_center)].set_char(rank_char);
            buf[(right_x + 1, y_center)]
                .set_style(Style::default().fg(theme::TEXT_DIM).bg(theme::BG));
        }
    }

    let bottom_y = inner.y + 1 + 8 * tile_h;
    if bottom_y < inner.y + inner.height {
        for (i, ch) in file_chars.iter().enumerate() {
            let x = file_start_x + (i as u16) * tile_w + file_label_offset;
            if x < inner.x + inner.width {
                buf[(x, bottom_y)].set_char(*ch);
                buf[(x, bottom_y)].set_style(Style::default().fg(theme::TEXT_DIM).bg(theme::BG));
            }
        }
    }

    if let (Some(piece), Some((cx, cy))) = (drag_piece, drag_cursor) {
        render_drag_overlay(buf, piece, cx, cy, term_area, tile_w, tile_h);
    }
}

fn render_drag_overlay(
    buf: &mut ratatui::buffer::Buffer,
    piece: Piece,
    cursor_col: u16,
    cursor_row: u16,
    term_area: Rect,
    tile_w: u16,
    tile_h: u16,
) {
    let ch = piece.to_unicode();
    let fg = match piece.color {
        Color::White => theme::WHITE_PIECE,
        Color::Black => theme::BLACK_PIECE,
    };
    let overlay_style = Style::default()
        .fg(fg)
        .bg(theme::DRAG_OVERLAY_BG)
        .add_modifier(Modifier::BOLD);
    let bg_style = Style::default().bg(theme::DRAG_OVERLAY_BG);

    let start_col = cursor_col.saturating_sub(tile_w / 2);
    let start_row = cursor_row.saturating_sub(tile_h / 2);
    let center_dx = tile_w / 2;
    let center_dy = tile_h / 2;
    for dy in 0..tile_h {
        for dx in 0..tile_w {
            let x = start_col + dx;
            let y = start_row + dy;
            if x >= term_area.x
                && y >= term_area.y
                && x < term_area.x + term_area.width
                && y < term_area.y + term_area.height
            {
                if dx == center_dx && dy == center_dy {
                    buf[(x, y)].set_char(ch);
                    buf[(x, y)].set_style(overlay_style);
                } else {
                    buf[(x, y)].set_char(' ');
                    buf[(x, y)].set_style(bg_style);
                }
            }
        }
    }
}

fn render_sidebar(app: &App, frame: &mut Frame, area: Rect) {
    let sidebar_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER))
        .title(Span::styled(
            " DATA ",
            Style::default().fg(theme::NEON_CYAN),
        ));
    let inner = sidebar_block.inner(area);
    frame.render_widget(sidebar_block, area);
    if inner.height < 3 || inner.width < 5 {
        return;
    }
    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(Span::styled(
        "MOVE LOG",
        Style::default()
            .fg(theme::NEON_GOLD)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        "\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}",
        Style::default().fg(theme::BORDER),
    )));

    // Move pairs
    let moves = &app.game.move_history;
    let mut i = 0;
    let mut move_num = 1;
    while i < moves.len() {
        let white_san = &moves[i].san;
        let black_san = if i + 1 < moves.len() {
            moves[i + 1].san.as_str()
        } else {
            ""
        };

        lines.push(Line::from(vec![
            Span::styled(
                format!("{:>2}. ", move_num),
                Style::default().fg(theme::TEXT_DIM),
            ),
            Span::styled(
                format!("{:<7}", white_san),
                Style::default().fg(theme::NEON_GREEN),
            ),
            Span::styled(
                black_san.to_string(),
                Style::default().fg(theme::NEON_MAGENTA),
            ),
        ]));

        i += 2;
        move_num += 1;
    }

    if !moves.is_empty() {
        lines.push(Line::raw(""));
    }

    lines.push(Line::from(Span::styled(
        "CAPTURED",
        Style::default()
            .fg(theme::NEON_GOLD)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        "\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}",
        Style::default().fg(theme::BORDER),
    )));

    let mut white_captured = Vec::new();
    let mut black_captured = Vec::new();

    for m in moves {
        if let Some(captured) = &m.captured {
            match captured.color {
                Color::White => black_captured.push(captured.to_unicode()),
                Color::Black => white_captured.push(captured.to_unicode()),
            }
        }
    }

    if !white_captured.is_empty() {
        let captured_str: String = white_captured.into_iter().collect();
        lines.push(Line::from(Span::styled(
            captured_str,
            Style::default().fg(theme::NEON_GREEN),
        )));
    }
    if !black_captured.is_empty() {
        let captured_str: String = black_captured.into_iter().collect();
        lines.push(Line::from(Span::styled(
            captured_str,
            Style::default().fg(theme::NEON_MAGENTA),
        )));
    }

    lines.push(Line::raw(""));
    let (status_text, status_fg) = match &app.game.status {
        chesslib::GameStatus::InProgress => ("In Progress".to_string(), theme::NEON_GREEN),
        chesslib::GameStatus::Check(c) => (format!("{} in Check", c), theme::NEON_GOLD),
        chesslib::GameStatus::Checkmate(c) => {
            (format!("Checkmate! {} loses", c), theme::DANGER_RED)
        }
        chesslib::GameStatus::Stalemate => ("Stalemate".to_string(), theme::NEON_CYAN),
        chesslib::GameStatus::Resigned(c) => (format!("{} Resigned", c), theme::DANGER_RED),
        chesslib::GameStatus::FlagFall(c) => (format!("{} Flagged", c), theme::CLOCK_LOW),
    };
    lines.push(Line::from(Span::styled(
        status_text,
        Style::default().fg(status_fg),
    )));

    let max_lines = inner.height as usize;
    if lines.len() > max_lines {
        let skip = lines.len() - max_lines;
        lines = lines.into_iter().skip(skip).collect();
    }

    let para = Paragraph::new(lines).wrap(Wrap { trim: false });
    frame.render_widget(para, inner);
}

fn render_console(app: &App, frame: &mut Frame, area: Rect) {
    let console_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER))
        .title(Span::styled(
            " CONSOLE ",
            Style::default().fg(theme::NEON_CYAN),
        ));

    let inner = console_block.inner(area);
    frame.render_widget(console_block, area);

    // Render rain behind console text o_O
    effects::render_matrix_rain(inner, frame.buffer_mut(), &app.effects);

    let max_messages = inner.height as usize;
    let start = if app.messages.len() > max_messages {
        app.messages.len() - max_messages
    } else {
        0
    };

    let mut lines: Vec<Line> = Vec::new();
    for (text, kind) in &app.messages[start..] {
        let (prefix, prefix_color) = match kind {
            MessageKind::System => ("[SYSTEM]", theme::NEON_GREEN),
            MessageKind::Neural => ("[NEURAL-NET]", theme::NEON_MAGENTA),
            MessageKind::Clock => ("[CLOCK]", theme::NEON_GOLD),
            MessageKind::Error => ("[ERROR]", theme::DANGER_RED),
        };

        lines.push(Line::from(vec![
            Span::styled(
                format!("{} ", prefix),
                Style::default()
                    .fg(prefix_color)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(text.clone(), Style::default().fg(theme::NEON_CYAN)),
        ]));
    }

    let para = Paragraph::new(lines);
    frame.render_widget(para, inner);
}

fn render_input(app: &App, frame: &mut Frame, area: Rect) {
    let input_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER));

    let inner = input_block.inner(area);
    frame.render_widget(input_block, area);

    if inner.width < 10 || inner.height < 1 {
        return;
    }

    let mut spans: Vec<Span> = Vec::new();

    // TODO: A placeholder for authenticating networked connection with an external client connection
    let is_api_key_mode = app.input.mode == InputMode::AwaitingApiKey;

    if is_api_key_mode {
        // API key entry mode: different prompt, masked text
        spans.push(Span::styled(
            "API KEY> ",
            Style::default()
                .fg(theme::NEON_GOLD)
                .add_modifier(Modifier::BOLD),
        ));

        // Mask the key: show last 4 chars, mask the rest
        let buf = &app.input.buffer;
        if buf.len() > 4 {
            let masked: String = "\u{2022}".repeat(buf.len() - 4);
            spans.push(Span::styled(masked, Style::default().fg(theme::TEXT_DIM)));
            spans.push(Span::styled(
                buf[buf.len() - 4..].to_string(),
                Style::default().fg(theme::NEON_CYAN),
            ));
        } else {
            spans.push(Span::styled(
                buf.clone(),
                Style::default().fg(theme::NEON_CYAN),
            ));
        }
    } else {
        // Normal prompt
        spans.push(Span::styled(
            "> ",
            Style::default()
                .fg(theme::NEON_GREEN)
                .add_modifier(Modifier::BOLD),
        ));
        // REPL text
        spans.push(Span::styled(
            app.input.buffer.clone(),
            Style::default().fg(theme::NEON_CYAN),
        ));
    }

    // Cursor indicator
    if matches!(app.mode, AppMode::PlayerTurn) {
        let flash = app.effects.frame_count % 20 < 10;
        if flash {
            spans.push(Span::styled(
                "\u{2588}",
                Style::default().fg(theme::NEON_GREEN),
            ));
        }
    }
    if !is_api_key_mode && !app.input.completions.is_empty() {
        spans.push(Span::raw("  "));

        for (i, comp) in app.input.completions.iter().enumerate() {
            let is_selected = app.input.selected_completion == Some(i);
            if is_selected {
                spans.push(Span::styled(
                    format!("[{}]", comp),
                    Style::default()
                        .fg(theme::NEON_GOLD)
                        .add_modifier(Modifier::BOLD),
                ));
            } else {
                spans.push(Span::styled(
                    format!("[{}]", comp),
                    Style::default().fg(theme::TEXT_DIM),
                ));
            }
            spans.push(Span::raw(" "));
        }
    }
    let help_text = if is_api_key_mode {
        "ENTER=submit ESC=cancel"
    } else {
        match app.mode {
            AppMode::PlayerTurn => "TAB=cycle ENTER=play",
            AppMode::AwaitingOpponent => "Ctrl-C=quit",
            AppMode::GameOver => "Any key=quit",
        }
    };
    let line = Line::from(spans);
    let para = Paragraph::new(vec![line]);
    frame.render_widget(para, inner);
    let help_len = help_text.len() as u16;
    if inner.width > help_len + 2 {
        let help_x = inner.x + inner.width - help_len;
        let help_y = inner.y;
        let buf = frame.buffer_mut();
        for (i, ch) in help_text.chars().enumerate() {
            let x = help_x + i as u16;
            if x < inner.x + inner.width {
                buf[(x, help_y)].set_char(ch);
                buf[(x, help_y)].set_style(Style::default().fg(theme::TEXT_DIM).bg(theme::BG));
            }
        }
    }
}
