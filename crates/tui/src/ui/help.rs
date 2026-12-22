use crate::{
    app::App,
    ui::{popup, shortcuts, theme},
};
use ratatui::{
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

pub fn render(frame: &mut Frame, app: &App) {
    let mut lines = vec![Line::styled("NAVIGATION", theme::heading(theme::ACCENT))];
    for (key, label) in shortcuts::GLOBAL {
        lines.push(binding(key, label));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        "THIS VIEW",
        theme::heading(theme::category(app.current_tab)),
    ));
    for (key, label) in shortcuts::contextual(app) {
        lines.push(binding(key, label));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        "Esc / Enter / ?  Close help",
        Style::default().fg(theme::MUTED),
    ));
    let area = popup(frame, 70, 22);
    frame.render_widget(
        Paragraph::new(lines).block(theme::block("Keyboard help", theme::HEALTH)),
        area,
    );
}
fn binding(key: &str, label: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{key:<17}"), theme::heading(theme::KEY)),
        Span::raw(label.to_string()),
    ])
}
