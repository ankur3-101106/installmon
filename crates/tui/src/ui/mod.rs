pub mod audit;
pub mod dashboard;
pub mod events;
pub mod help;
pub mod service;
pub mod sessions;
pub mod software;

use crate::app::{App, CurrentTab};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph, Tabs},
    Frame,
};

pub const ACCENT: Color = Color::Cyan;
pub const MUTED: Color = Color::DarkGray;
pub const TEXT: Color = Color::Gray;
pub const SELECTED: Style = Style::new()
    .bg(Color::DarkGray)
    .fg(Color::White)
    .add_modifier(Modifier::BOLD);

pub fn panel(title: impl Into<String>) -> Block<'static> {
    Block::default()
        .title(format!(" {} ", title.into()))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(MUTED))
}

/// Wrap before rendering so page scrolling can stop at the actual last line.
pub fn text_panel(frame: &mut Frame, title: &str, text: &str, area: Rect, scroll: u16) -> u16 {
    let width = area.width.saturating_sub(2).max(1) as usize;
    let mut lines: Vec<Line> = Vec::new();
    for logical in text.split('\n') {
        let mut current = String::new();
        let mut used = 0;
        for ch in logical.chars() {
            let ch_width = Line::raw(ch.to_string()).width();
            if used + ch_width > width && !current.is_empty() {
                lines.push(Line::raw(std::mem::take(&mut current)));
                used = 0;
            }
            current.push(ch);
            used += ch_width;
        }
        lines.push(Line::raw(current));
    }
    let max_scroll = lines
        .len()
        .saturating_sub(area.height.saturating_sub(2) as usize);
    let offset = (scroll as usize).min(max_scroll).min(u16::MAX as usize) as u16;
    frame.render_widget(
        Paragraph::new(lines)
            .style(Style::default().fg(TEXT))
            .block(panel(title))
            .scroll((offset, 0)),
        area,
    );
    max_scroll.min(u16::MAX as usize) as u16
}

pub fn popup(frame: &mut Frame, width: u16, height: u16) -> Rect {
    let area = frame.area();
    let width = width.min(area.width.saturating_sub(2));
    let height = height.min(area.height.saturating_sub(2));
    let rect = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, rect);
    rect
}

/// Wide terminals show details beside the list; compact terminals show one at a time.
pub fn master_detail(area: Rect, open: bool) -> (Option<Rect>, Option<Rect>) {
    if !open {
        return (Some(area), None);
    }
    if area.width < 110 {
        return (None, Some(area));
    }
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(52), Constraint::Percentage(48)])
        .split(area);
    (Some(cols[0]), Some(cols[1]))
}

pub fn context_keys(app: &App) -> &'static str {
    if app.search_backup.is_some() {
        return "Type to search   Enter apply   Esc cancel";
    }
    if app.inventory_dialog.is_some() {
        return "Choose an inventory action   Esc back";
    }
    if app.service_dialog.is_some() {
        return "Choose a service action   Esc back";
    }
    if app.showing_help {
        return "Esc / Enter close help";
    }
    match app.current_tab {
        CurrentTab::Dashboard => "2 inventory   5 health   6 monitoring   j/k scroll",
        CurrentTab::Software if app.details_open => {
            "Esc list   PgUp/PgDn details   m actions   j/k select"
        }
        CurrentTab::Software => "/ search   f all/missing   s scan   Enter details   m actions",
        CurrentTab::Sessions | CurrentTab::Events if app.details_open => {
            "Esc list   PgUp/PgDn details   j/k select"
        }
        CurrentTab::Sessions | CurrentTab::Events => "j/k select   PgUp/PgDn page   Enter details",
        CurrentTab::Audit => "j/k scroll   PgUp/PgDn page   r recheck",
        CurrentTab::Service => "Enter actions   j/k scroll   PgUp/PgDn page",
    }
}

pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();
    if area.width < 72 || area.height < 20 {
        text_panel(frame, "InstallMon", "Resize the terminal to at least 72 columns by 20 rows.\nRecommended: 100 columns or wider.\n\nq quits; Ctrl+C always quits.", area, 0);
        return;
    }
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(3),
            Constraint::Min(1),
            Constraint::Length(3),
        ])
        .split(area);
    let scope = if app.is_system {
        "System scope"
    } else {
        "User scope"
    };
    frame.render_widget(
        Paragraph::new(format!(
            " InstallMon  |  {}  |  {}",
            scope,
            match app.current_tab {
                CurrentTab::Dashboard => "Overview",
                CurrentTab::Software => "Software",
                CurrentTab::Sessions => "Sessions",
                CurrentTab::Events => "Events",
                CurrentTab::Audit => "Health",
                CurrentTab::Service => "Service",
            }
        ))
        .style(Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)),
        rows[0],
    );
    let titles = CurrentTab::titles();
    frame.render_widget(
        Tabs::new(titles)
            .select(app.current_tab as usize)
            .divider(" ")
            .padding("", "")
            .style(Style::default().fg(TEXT))
            .highlight_style(SELECTED)
            .block(panel("Navigation")),
        rows[1],
    );
    match app.current_tab {
        CurrentTab::Dashboard => dashboard::render(frame, app, rows[2]),
        CurrentTab::Software => software::render(frame, app, rows[2]),
        CurrentTab::Sessions => sessions::render(frame, app, rows[2]),
        CurrentTab::Events => events::render(frame, app, rows[2]),
        CurrentTab::Audit => audit::render(frame, app, rows[2]),
        CurrentTab::Service => service::render(frame, app, rows[2]),
    }
    let status = app
        .status_message
        .as_ref()
        .filter(|(_, time)| time.elapsed().as_secs() < 15)
        .map(|(message, _)| message.as_str())
        .unwrap_or("Ready.");
    let footer = vec![
        Line::from(context_keys(app)).style(Style::default().fg(ACCENT)),
        Line::from(if app.has_modal() {
            "Esc back   Ctrl+C quit"
        } else {
            "Tab / 1–6 views   r refresh   ? help   q quit"
        })
        .style(Style::default().fg(MUTED)),
        Line::from(status).style(Style::default().fg(TEXT)),
    ];
    frame.render_widget(Paragraph::new(footer), rows[3]);
    if let Some(dialog) = &app.inventory_dialog {
        software::render_dialog(frame, dialog);
    }
    if let Some(dialog) = &app.service_dialog {
        service::render_dialog(frame, app, dialog);
    }
    if app.showing_help {
        help::render(frame, app);
    }
}
