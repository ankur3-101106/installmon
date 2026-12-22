pub mod audit;
pub mod dashboard;
pub mod events;
pub mod help;
pub mod service;
pub mod sessions;
mod shell;
pub mod shortcuts;
pub mod software;
pub mod theme;

use crate::app::App;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph},
    Frame,
};
pub use theme::{ACCENT, MUTED, TEXT};

pub fn panel(title: impl Into<String>) -> Block<'static> {
    theme::block(title, ACCENT)
}

fn line_style(text: &str, color: Color) -> Line<'static> {
    if !text.is_empty()
        && text.chars().any(|c| c.is_ascii_alphabetic())
        && text.chars().all(|c| !c.is_ascii_lowercase())
        && !text.contains('/')
    {
        return Line::styled(text.to_string(), theme::heading(color));
    }
    if let Some((key, description)) = text.split_once("  ") {
        if ["k / Esc", "r", "l", "d", "y", "n / Esc", "Enter", "Esc"].contains(&key) {
            return Line::from(vec![
                Span::styled(
                    format!("{key}  "),
                    theme::heading(if key == "d" || key == "y" {
                        Color::Red
                    } else {
                        theme::KEY
                    }),
                ),
                Span::raw(description.trim_start().to_string()),
            ]);
        }
    }
    if let Some((key, value)) = text.split_once(':') {
        if key.len() <= 24 && key.chars().all(|c| c.is_alphabetic() || c == ' ') {
            let (value, rest) = value
                .trim_start()
                .split_once("  |  ")
                .unwrap_or((value.trim_start(), ""));
            let mut spans = vec![
                Span::styled(format!("{key}: "), Style::default().fg(MUTED)),
                Span::styled(value.to_string(), theme::state(value)),
            ];
            if !rest.is_empty() {
                spans.push(Span::raw(format!("  |  {rest}")));
            }
            return Line::from(spans);
        }
    }
    if text.starts_with("> ") {
        return Line::styled(text.to_string(), theme::selection(color));
    }
    Line::raw(text.to_string())
}

pub fn text_panel(frame: &mut Frame, title: &str, text: &str, area: Rect, scroll: u16) -> u16 {
    text_panel_color(frame, title, text, area, scroll, ACCENT)
}

/// Wrap styled spans before drawing, so scrolling stops at the actual last line.
pub fn text_panel_color(
    frame: &mut Frame,
    title: &str,
    text: &str,
    area: Rect,
    scroll: u16,
    color: Color,
) -> u16 {
    let width = area.width.saturating_sub(2).max(1) as usize;
    let mut lines = Vec::new();
    for logical in text.split('\n') {
        let source = line_style(logical, color);
        let mut spans = Vec::new();
        let mut used = 0;
        for span in source.spans {
            let style = source.style.patch(span.style);
            let mut chunk = String::new();
            for ch in span.content.chars() {
                let size = Line::raw(ch.to_string()).width();
                if used + size > width && (used > 0 || !chunk.is_empty()) {
                    spans.push(Span::styled(std::mem::take(&mut chunk), style));
                    lines.push(Line::from(std::mem::take(&mut spans)));
                    used = 0;
                }
                chunk.push(ch);
                used += size;
            }
            if !chunk.is_empty() {
                spans.push(Span::styled(chunk, style));
            }
        }
        lines.push(Line::from(spans));
    }
    let max_scroll = lines
        .len()
        .saturating_sub(area.height.saturating_sub(2) as usize)
        .min(u16::MAX as usize) as u16;
    frame.render_widget(
        Paragraph::new(lines)
            .style(Style::default().fg(TEXT))
            .block(theme::block(title, color))
            .scroll((scroll.min(max_scroll), 0)),
        area,
    );
    max_scroll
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

/// Retained for callers that need a plain-text summary of contextual controls.
pub fn context_keys(app: &App) -> String {
    shortcuts::contextual(app)
        .iter()
        .map(|(key, label)| format!("{key} {label}"))
        .collect::<Vec<_>>()
        .join("   ")
}

pub fn render(frame: &mut Frame, app: &App) {
    if shell::render(frame, app) {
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
    if std::env::var_os("NO_COLOR").is_some() {
        theme::monochrome(frame.buffer_mut());
    }
}
