//! Shared category colors, readable selections, and semantic status styles.
use crate::app::{CurrentTab, NoticeKind};
use installmon_database::BinaryStatus;
use ratatui::{
    buffer::Buffer,
    style::{Color, Modifier, Style},
    widgets::{Block, BorderType, Borders},
};

pub const ACCENT: Color = Color::Cyan;
pub const OVERVIEW: Color = Color::Cyan;
pub const SOFTWARE: Color = Color::Green;
pub const SESSIONS: Color = Color::Yellow;
pub const EVENTS: Color = Color::LightBlue;
pub const HEALTH: Color = Color::Magenta;
pub const SERVICE: Color = Color::LightRed;
pub const MUTED: Color = Color::Indexed(244);
pub const TEXT: Color = Color::Reset;
pub const KEY: Color = Color::Green;

pub fn category(tab: CurrentTab) -> Color {
    match tab {
        CurrentTab::Dashboard => OVERVIEW,
        CurrentTab::Software => SOFTWARE,
        CurrentTab::Sessions => SESSIONS,
        CurrentTab::Events => EVENTS,
        CurrentTab::Audit => HEALTH,
        CurrentTab::Service => SERVICE,
    }
}
pub fn selection(color: Color) -> Style {
    Style::default()
        .fg(color)
        .add_modifier(Modifier::BOLD | Modifier::ITALIC)
}
pub fn heading(color: Color) -> Style {
    Style::default().fg(color).add_modifier(Modifier::BOLD)
}
pub fn block(title: impl Into<String>, color: Color) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(color))
        .title(ratatui::text::Span::styled(
            format!(" {} ", title.into()),
            heading(color),
        ))
}
pub fn binary(status: BinaryStatus) -> Style {
    Style::default().fg(match status {
        BinaryStatus::Present => Color::Green,
        BinaryStatus::Missing => Color::Red,
        BinaryStatus::Inaccessible => Color::Yellow,
        BinaryStatus::Unknown => MUTED,
    })
}
pub fn state(value: &str) -> Style {
    let color = match value.trim().to_ascii_lowercase().as_str() {
        "running" | "present" | "completed" | "enabled" => Color::Green,
        "missing" | "failed" | "error" => Color::Red,
        "active" | "stopped" | "inactive" | "interrupted" | "inaccessible" | "not enabled" => {
            Color::Yellow
        }
        _ => TEXT,
    };
    Style::default().fg(color)
}
pub fn notice(kind: NoticeKind) -> (Color, &'static str) {
    match kind {
        NoticeKind::Info => (ACCENT, "INFO"),
        NoticeKind::Success => (Color::Green, "OK"),
        NoticeKind::Warning => (Color::Yellow, "WARN"),
        NoticeKind::Error => (Color::Red, "ERROR"),
    }
}
/// Keep text, cursor markers, and emphasis when color is disabled.
pub fn monochrome(buffer: &mut Buffer) {
    for cell in &mut buffer.content {
        cell.fg = Color::Reset;
        cell.bg = Color::Reset;
    }
}
