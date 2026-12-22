use super::theme;
use crate::{app::App, ui::text_panel_color};
use ratatui::{layout::Rect, Frame};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let mut text = format!("DATABASE\n{}\n\nINVENTORY\n{} entries checked. Paths are checked when data is refreshed.\n\nFINDINGS ({})\n", app.integrity_status, app.software_list.len(), app.audit_warnings.len());
    if app.audit_warnings.is_empty() {
        text.push_str("No findings in the current snapshot.\nThis check does not verify binary hashes or software origins.\n");
    } else {
        for (index, warning) in app.audit_warnings.iter().enumerate() {
            text.push_str(&format!("{}. {}\n\n", index + 1, warning));
        }
    }
    text.push_str("\nNEXT STEPS\nFor missing files: open Software (2), press f for missing entries, then m.\nPress r to recheck. Session checks cover the most recent 100 sessions.");
    app.detail_scroll_limit.set(text_panel_color(
        frame,
        "Health · PgUp/PgDn scroll",
        &text,
        area,
        app.detail_scroll,
        theme::HEALTH,
    ));
}
