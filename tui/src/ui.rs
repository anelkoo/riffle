//! Drawing. Layout: header, library | tracks, now-playing bar, status line.

use crate::app::{App, FIXED_ROWS, Focus, Popup};
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Cell, Clear, LineGauge, List, ListItem, Paragraph, Row, Table, Wrap,
};

const ACCENT: Color = Color::Cyan;
const DIM: Color = Color::DarkGray;

fn mmss(ms: u32) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

fn pane(title: &str, focused: bool) -> Block<'_> {
    let color = if focused { ACCENT } else { DIM };
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(color))
        .title(Span::styled(format!(" {title} "), Style::new().fg(color).bold()))
}

pub fn draw(f: &mut Frame, app: &mut App) {
    let [header, body, player, status] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(4),
        Constraint::Length(1),
    ])
    .areas(f.area());

    draw_header(f, app, header);
    let [left, right] = Layout::horizontal([Constraint::Percentage(28), Constraint::Percentage(72)]).areas(body);
    draw_library(f, app, left);
    draw_tracks(f, app, right);
    draw_player(f, app, player);

    let status_line = Line::from(vec![
        Span::styled(app.status.clone(), Style::new().fg(if app.status.starts_with('!') { Color::Red } else { DIM })),
    ]);
    let keys = Line::from(" / search  space pause  n/b next/prev  a queue  f like  d device  ? help  q quit ").fg(DIM).alignment(Alignment::Right);
    f.render_widget(Paragraph::new(status_line), status);
    f.render_widget(Paragraph::new(keys), status);

    match &app.popup {
        Popup::Search(text) => draw_search(f, text),
        Popup::Help => draw_help(f),
        Popup::Queue(q) => draw_queue(f, q),
        Popup::None | Popup::Pick(_) => {}
    }
    if let Popup::Pick(p) = &mut app.popup {
        let area = centered(f.area(), 60, (p.items.len() as u16 + 2).min(20));
        f.render_widget(Clear, area);
        let list = List::new(p.items.iter().map(|(label, _)| ListItem::new(label.clone())))
            .block(pane(&p.title, true))
            .highlight_style(highlight(true))
            .highlight_symbol("▌");
        f.render_stateful_widget(list, area, &mut p.state);
    }
}

fn draw_queue(f: &mut Frame, q: &[riffle_core::api::Track]) {
    let mut lines: Vec<Line> = q
        .iter()
        .take(20)
        .enumerate()
        .map(|(i, t)| {
            Line::from(vec![
                Span::styled(format!(" {:>2}  ", i + 1), Style::new().fg(DIM)),
                Span::raw(t.name.clone()),
                Span::styled(format!("  {}", t.artists), Style::new().fg(DIM)),
            ])
        })
        .collect();
    if lines.is_empty() {
        lines.push(Line::from(" Queue is empty").fg(DIM));
    }
    lines.push(Line::raw(""));
    lines.push(Line::from(" Press any key to close").fg(DIM));
    let area = centered(f.area(), 70, lines.len() as u16 + 2);
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(lines).block(pane("Up next", true)), area);
}

fn draw_header(f: &mut Frame, app: &App, area: Rect) {
    let device = app.now.as_ref().map(|n| format!("  on {}", n.device)).unwrap_or_default();
    let line = Line::from(vec![
        Span::styled(" RIFFLE ", Style::new().fg(Color::Black).bg(ACCENT).bold()),
        Span::raw("  "),
        Span::styled(app.user.clone(), Style::new().bold()),
        Span::styled(device, Style::new().fg(DIM)),
    ]);
    f.render_widget(Paragraph::new(line), area);
}

fn draw_library(f: &mut Frame, app: &mut App, area: Rect) {
    app.library_area = area;
    let mut items: Vec<ListItem> = FIXED_ROWS
        .iter()
        .map(|(icon, name)| ListItem::new(Line::from(vec![Span::styled(*icon, Style::new().fg(Color::Magenta)), Span::raw(*name)])))
        .collect();
    items.extend(app.playlists.iter().map(|p| {
        ListItem::new(Line::from(vec![
            Span::styled("♪ ", Style::new().fg(DIM)),
            Span::raw(p.name.clone()),
        ]))
    }));
    let focused = app.focus == Focus::Library;
    let list = List::new(items)
        .block(pane("Library", focused))
        .highlight_style(highlight(focused))
        .highlight_symbol("▌");
    f.render_stateful_widget(list, area, &mut app.library);
}

fn highlight(focused: bool) -> Style {
    if focused {
        Style::new().fg(Color::Black).bg(ACCENT).add_modifier(Modifier::BOLD)
    } else {
        Style::new().add_modifier(Modifier::REVERSED)
    }
}

fn draw_tracks(f: &mut Frame, app: &mut App, area: Rect) {
    app.tracks_area = area;
    let focused = app.focus == Focus::Tracks;
    let playing_uri = app.now.as_ref().and_then(|n| n.track.as_ref()).map(|t| t.uri.as_str());
    let title = if app.loading { format!("{} (loading...)", app.title) } else { app.title.clone() };

    let rows = app.tracks.iter().enumerate().map(|(i, t)| {
        let is_current = Some(t.uri.as_str()) == playing_uri;
        let num = if is_current { "▶".to_string() } else { (i + 1).to_string() };
        let row = Row::new(vec![
            Cell::from(num),
            Cell::from(t.name.clone()),
            Cell::from(t.artists.clone()),
            Cell::from(t.album.clone()),
            Cell::from(mmss(t.duration_ms)),
        ]);
        if is_current { row.style(Style::new().fg(ACCENT).bold()) } else { row }
    });
    let table = Table::new(
        rows,
        [
            Constraint::Length(4),
            Constraint::Percentage(38),
            Constraint::Percentage(28),
            Constraint::Percentage(26),
            Constraint::Length(6),
        ],
    )
    .header(Row::new(vec!["#", "Title", "Artist", "Album", "Time"]).style(Style::new().fg(DIM).bold()))
    .block(pane(&title, focused))
    .row_highlight_style(highlight(focused))
    .column_spacing(1);
    f.render_stateful_widget(table, area, &mut app.table);
}

fn draw_player(f: &mut Frame, app: &App, area: Rect) {
    let block = pane("Now Playing", false);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let Some(now) = &app.now else {
        let hint = "Nothing playing. Open Spotify on this PC or your phone, then press Enter on a song.";
        f.render_widget(Paragraph::new(hint).fg(DIM).wrap(Wrap { trim: true }), inner);
        return;
    };
    let [info, bar] = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(inner);

    let (name, artists, dur) = match &now.track {
        Some(t) => (t.name.clone(), t.artists.clone(), t.duration_ms),
        None => ("Unknown".into(), String::new(), 0),
    };
    let icon = if now.is_playing { "▶ " } else { "⏸ " };
    let flags = format!(
        "{}{}vol {}%",
        if now.shuffle { "shuffle  " } else { "" },
        if now.repeat { "repeat  " } else { "" },
        now.volume.map(|v| v.to_string()).unwrap_or("-".into()),
    );
    let left = Line::from(vec![
        Span::styled(icon, Style::new().fg(ACCENT)),
        Span::styled(name, Style::new().bold()),
        Span::styled(format!("  {artists}"), Style::new().fg(DIM)),
    ]);
    f.render_widget(Paragraph::new(left), info);
    f.render_widget(Paragraph::new(Line::from(flags).fg(DIM).alignment(Alignment::Right)), info);

    let progress = now.progress_ms.min(dur);
    let ratio = if dur > 0 { progress as f64 / dur as f64 } else { 0.0 };
    let gauge = LineGauge::default()
        .ratio(ratio)
        .label(format!("{} / {}", mmss(progress), mmss(dur)))
        .filled_style(Style::new().fg(ACCENT))
        .unfilled_style(Style::new().fg(DIM));
    f.render_widget(gauge, bar);
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let w = width.min(area.width);
    let h = height.min(area.height);
    Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - h) / 2, w, h)
}

fn draw_search(f: &mut Frame, text: &str) {
    let area = centered(f.area(), 60, 3);
    f.render_widget(Clear, area);
    let input = Paragraph::new(Line::from(vec![Span::raw(text.to_string()), Span::styled("█", Style::new().fg(ACCENT))]))
        .block(pane("Search songs (Enter to search, Esc to close)", true));
    f.render_widget(input, area);
}

fn draw_help(f: &mut Frame) {
    let keys = [
        ("↑ ↓  j k", "move"),
        ("Tab  ← →", "switch pane"),
        ("Enter", "open playlist / play song"),
        ("Mouse", "click to select, click again to play, wheel to scroll"),
        ("Space", "play / pause"),
        ("n  b", "next / previous song"),
        ("h  l", "back / forward 10 s"),
        ("+  -", "volume"),
        ("s", "shuffle on/off"),
        ("a", "add song to queue"),
        ("u", "show queue (up next)"),
        ("f", "like / unlike song"),
        ("p", "add song to a playlist"),
        ("d", "choose device (PC, phone...)"),
        ("/", "search"),
        ("g  G", "top / bottom"),
        ("q", "quit"),
    ];
    let lines: Vec<Line> = keys
        .iter()
        .map(|(k, v)| Line::from(vec![Span::styled(format!("  {k:<10}"), Style::new().fg(ACCENT).bold()), Span::raw(*v)]))
        .chain([Line::raw(""), Line::from("  Press any key to close").fg(DIM)])
        .collect();
    let area = centered(f.area(), 64, lines.len() as u16 + 2);
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(lines).block(pane("Keys", true)), area);
}
