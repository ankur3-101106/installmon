use crate::{
    app::{App, InventoryDialog},
    ui::{master_detail, panel, popup, text_panel, SELECTED},
};
use installmon_database::BinaryStatus;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::Line,
    widgets::{Cell, Row, Table, TableState},
    Frame,
};

pub fn render(frame: &mut Frame, app: &App, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(area);
    let software = app.visible_software();
    let search = if app.search_backup.is_some() {
        "Search (typing)"
    } else {
        "Search"
    };
    frame.render_widget(
        ratatui::widgets::Paragraph::new(format!(
            "{}: {}  |  Filter: {}  |  {} of {} entries",
            search,
            if app.software_query.is_empty() {
                "all"
            } else {
                &app.software_query
            },
            if app.missing_only { "missing" } else { "all" },
            software.len(),
            app.software_list.len()
        )),
        rows[0],
    );
    let (list, detail) = master_detail(rows[1], app.details_open);
    if let Some(area) = list {
        if software.is_empty() {
            text_panel(frame, "Software", "No matching entries.\n\nPress f to switch all/missing.\nPress / to change the search.\nPress s to scan for executables.", area, 0);
        } else {
            let rows = software.iter().map(|sw| {
                let status = sw.binary_status();
                Row::new(vec![
                    Cell::from(sw.name.clone()),
                    Cell::from(sw.scope.to_string()),
                    Cell::from(status.to_string()).style(Style::default().fg(status_color(status))),
                    Cell::from(
                        sw.primary_binary_path
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| "-".into()),
                    ),
                ])
            });
            let table = Table::new(
                rows,
                [
                    Constraint::Percentage(28),
                    Constraint::Length(7),
                    Constraint::Length(12),
                    Constraint::Min(10),
                ],
            )
            .header(
                Row::new(["Name", "Scope", "Status", "Recorded path"])
                    .style(Style::default().fg(super::ACCENT)),
            )
            .row_highlight_style(SELECTED)
            .highlight_symbol("> ")
            .block(panel(format!(
                "Software · {} / {}",
                app.selected_software + 1,
                software.len()
            )));
            frame.render_stateful_widget(
                table,
                area,
                &mut TableState::default().with_selected(Some(app.selected_software)),
            );
        }
    }
    if let Some(area) = detail {
        if let Some(sw) = software.get(app.selected_software) {
            let history = match app.db.get_installations_for_software(sw.id) {
                Ok(installs) if installs.is_empty() => {
                    "No linked installation history. Discovery alone does not establish origin."
                        .into()
                }
                Ok(installs) => installs
                    .iter()
                    .map(|i| {
                        format!(
                            "{}  {}  {}",
                            i.installed_at.format("%Y-%m-%d %H:%M"),
                            i.installer.as_deref().unwrap_or("unknown installer"),
                            i.classification
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
                Err(error) => format!("Could not load installation history: {}", error),
            };
            let text = format!("{}\nStatus: {}  |  Scope: {}\n\nRECORDED PATH\n{}\n\nHISTORY\n{}\n\nDISCOVERY\nFirst seen: {}\nLast seen: {}\nID: {}\n\nMETADATA\n{}", sw.name, sw.binary_status(), sw.scope,
                sw.primary_binary_path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "Unknown".into()), history,
                sw.discovered_at, sw.last_seen_at, sw.id, serde_json::to_string_pretty(&sw.metadata).unwrap_or_default());
            app.detail_scroll_limit.set(text_panel(
                frame,
                "Software details · PgUp/PgDn scroll",
                &text,
                area,
                app.detail_scroll,
            ));
        } else {
            text_panel(
                frame,
                "Software details",
                "No entry selected. Press Esc to return to the list.",
                area,
                0,
            );
        }
    }
}

fn status_color(status: BinaryStatus) -> Color {
    match status {
        BinaryStatus::Present => Color::Green,
        BinaryStatus::Missing => Color::Yellow,
        BinaryStatus::Inaccessible | BinaryStatus::Unknown => Color::Gray,
    }
}

fn compact(text: &str, width: usize) -> String {
    if Line::raw(text).width() <= width {
        return text.to_string();
    }
    let mut tail = Vec::new();
    let mut used = 1;
    for ch in text.chars().rev() {
        let size = Line::raw(ch.to_string()).width();
        if used + size > width {
            break;
        }
        tail.push(ch);
        used += size;
    }
    format!("…{}", tail.into_iter().rev().collect::<String>())
}

pub fn render_dialog(frame: &mut Frame, dialog: &InventoryDialog) {
    let area = popup(frame, 86, 17);
    let width = area.width.saturating_sub(2) as usize;
    let (sw, options) = match dialog {
        InventoryDialog::Choose(sw) => (sw, "k / Esc  Keep entry and history\nr        Recheck path\nl        Relink a moved executable\nd        Forget a missing entry\n\nRelink and forget apply only to missing paths.".to_string()),
        InventoryDialog::Relink(sw, input) => (sw, format!("New executable path (literal path):\n{}\n\nEnter  Relink and preserve history\nEsc    Back", compact(input, width))),
        InventoryDialog::Forget(sw) => (sw, "Forget this missing inventory record?\nEntries with linked installations are protected.\nNo files are removed.\n\ny  Confirm    n / Esc  Cancel".to_string()),
    };
    let text = format!(
        "{}\nID: {}\n{}\nStatus: {}\n\n{}",
        compact(&sw.name, width),
        sw.id,
        compact(
            &sw.primary_binary_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "No recorded path".into()),
            width
        ),
        sw.binary_status(),
        options
    );
    text_panel(frame, "Manage inventory entry", &text, area, 0);
}
