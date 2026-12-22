use crate::{
    app::App,
    ui::{popup, text_panel},
};
use ratatui::Frame;

pub fn render(frame: &mut Frame, app: &App) {
    let mut text = "NAVIGATION\nTab / Shift+Tab  Next / previous view\n1–6              Open a view\nr                Refresh data\nq / Ctrl+C       Quit (q closes menus first)\n\nTHIS VIEW\n".to_string();
    // Ignore the help modal itself when selecting the contextual instructions.
    text.push_str(match app.current_tab {
        crate::app::CurrentTab::Software => "/ search by name/path   f all/missing\ns scan   m manage selected entry\nj/k select   Enter details   Esc list\nPgUp/PgDn page list or scroll details",
        crate::app::CurrentTab::Sessions | crate::app::CurrentTab::Events => "j/k select   Enter details   Esc list\nPgUp/PgDn page list or scroll details",
        crate::app::CurrentTab::Service => "Enter / m open service actions\nj/k select an action   Enter continue\ny confirm   Esc cancel",
        _ => "j/k scroll   PgUp/PgDn page\nHome return to top",
    });
    text.push_str("\n\nEsc / Enter / ?  Close help");
    let area = popup(frame, 68, 19);
    text_panel(frame, "Keyboard help", &text, area, 0);
}
