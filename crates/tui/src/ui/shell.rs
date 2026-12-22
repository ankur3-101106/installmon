//! Archman-style shell: categories and summary on the left, workspace on the right.
use super::{audit, dashboard, events, service, sessions, shortcuts, software, text_panel, theme};
use crate::app::{App, CurrentTab, NoticeKind};
use installmon_database::BinaryStatus;
use installmon_platform::ServiceState;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
    Frame,
};

pub fn render(frame: &mut Frame, app: &App) -> bool {
    let area = frame.area();
    if area.width < 72 || area.height < 20 {
        text_panel(frame,"InstallMon","Resize the terminal to at least 72 columns by 20 rows.\nRecommended: 100 columns or wider.\n\nq quits; Ctrl+C always quits.",area,0);
        return false;
    }
    let scope = if app.is_system {
        "System scope"
    } else {
        "User scope"
    };
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::LightBlue))
        .title(Span::styled(
            format!(" InstallMon · {scope} "),
            theme::heading(theme::ACCENT),
        ));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);
    let footer_height = if area.height >= 30 {
        8
    } else if area.height >= 24 {
        6
    } else {
        5
    };
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(10),
            Constraint::Length(footer_height),
            Constraint::Length(1),
        ])
        .split(inner);
    let width = if area.width >= 100 { 24 } else { 20 };
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(width),
            Constraint::Length(1),
            Constraint::Min(1),
        ])
        .split(rows[0]);
    sidebar(frame, app, cols[0]);
    let workspace = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1)])
        .split(cols[2]);
    let searching = app.search_backup.is_some();
    let query = if app.current_tab == CurrentTab::Software {
        app.software_query.as_str()
    } else {
        ""
    };
    let search = if query.is_empty() && !searching {
        "Type to search names and paths (/)".to_string()
    } else {
        format!("{query}{}", if searching { "▏" } else { "" })
    };
    frame.render_widget(
        Paragraph::new(search)
            .style(if searching {
                theme::heading(theme::SOFTWARE)
            } else {
                Style::default().fg(theme::MUTED)
            })
            .block(theme::block(
                if searching {
                    "Search inventory · Enter apply / Esc cancel"
                } else {
                    "Search inventory"
                },
                theme::SOFTWARE,
            )),
        workspace[0],
    );
    match app.current_tab {
        CurrentTab::Dashboard => dashboard::render(frame, app, workspace[1]),
        CurrentTab::Software => software::render(frame, app, workspace[1]),
        CurrentTab::Sessions => sessions::render(frame, app, workspace[1]),
        CurrentTab::Events => events::render(frame, app, workspace[1]),
        CurrentTab::Audit => audit::render(frame, app, workspace[1]),
        CurrentTab::Service => service::render(frame, app, workspace[1]),
    }
    commands(frame, app, rows[1]);
    let (message, kind) = app
        .status_message
        .as_ref()
        .filter(|(_, time)| time.elapsed().as_secs() < 15)
        .map(|(message, _)| (message.as_str(), app.status_kind))
        .unwrap_or(("Ready. Press ? for all shortcuts.", NoticeKind::Info));
    let (color, label) = theme::notice(kind);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(format!("[{label}] "), theme::heading(color)),
            Span::styled(message, Style::default().fg(color)),
        ])),
        rows[2],
    );
    true
}

fn sidebar(frame: &mut Frame, app: &App, area: Rect) {
    let logo_height = if area.height >= 14 { 3 } else { 1 };
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(logo_height),
            Constraint::Min(8),
            Constraint::Length(if area.height >= 18 {
                6
            } else if area.height >= 14 {
                4
            } else {
                3
            }),
        ])
        .split(area);
    let logo = vec![
        Line::from(vec![
            Span::styled(" INSTALL", theme::heading(theme::ACCENT)),
            Span::styled("MON", theme::heading(theme::SOFTWARE)),
        ]),
        Line::styled(
            format!(" v{}", env!("CARGO_PKG_VERSION")),
            Style::default().fg(theme::MUTED),
        ),
    ];
    frame.render_widget(Paragraph::new(logo), rows[0]);
    let tabs = [
        CurrentTab::Dashboard,
        CurrentTab::Software,
        CurrentTab::Sessions,
        CurrentTab::Events,
        CurrentTab::Audit,
        CurrentTab::Service,
    ];
    let categories = tabs
        .iter()
        .zip(CurrentTab::titles())
        .map(|(tab, title)| {
            Line::from(vec![
                Span::styled(
                    if *tab == app.current_tab { "> " } else { "  " },
                    Style::default().fg(theme::category(*tab)),
                ),
                Span::styled(
                    title,
                    if *tab == app.current_tab {
                        theme::selection(theme::category(*tab))
                    } else {
                        Style::default().fg(theme::category(*tab))
                    },
                ),
            ])
        })
        .collect::<Vec<_>>();
    frame.render_widget(
        Paragraph::new(categories).block(theme::block("Categories", theme::ACCENT)),
        rows[1],
    );
    if rows[2].height >= 3 {
        let running = app.service_status.state == ServiceState::Running;
        let missing = app
            .software_list
            .iter()
            .filter(|sw| sw.binary_status() == BinaryStatus::Missing)
            .count();
        let info = vec![
            Line::styled(
                if running {
                    "● Running"
                } else {
                    "○ Inactive"
                },
                theme::state(if running { "running" } else { "inactive" }),
            ),
            Line::styled(
                format!("{missing}/{} missing", app.software_list.len()),
                Style::default().fg(if missing > 0 {
                    Color::Red
                } else {
                    theme::MUTED
                }),
            ),
            Line::styled(
                app.capabilities.distribution_name.clone(),
                Style::default().fg(theme::MUTED),
            ),
            Line::styled(
                app.capabilities.architecture.clone(),
                Style::default().fg(theme::MUTED),
            ),
        ];
        frame.render_widget(
            Paragraph::new(info).block(theme::block("System", theme::SESSIONS)),
            rows[2],
        );
    }
}

fn commands(frame: &mut Frame, app: &App, area: Rect) {
    let block = theme::block("Command list · ? all shortcuts", theme::HEALTH);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(inner);
    let global = if inner.height < 4 && !app.has_modal() {
        vec![
            ("Tab / 1–6", "Categories"),
            ("r ? /", "Refresh / help / search"),
            ("q / Ctrl+C", "Exit"),
        ]
    } else if app.has_modal() {
        vec![
            ("Esc", "Back / cancel"),
            ("Ctrl+C", "Exit"),
            ("?", "Help after closing"),
        ]
    } else if inner.height >= 6 {
        shortcuts::GLOBAL.to_vec()
    } else {
        vec![
            ("Tab / 1–6", "Categories"),
            ("/", "Search inventory"),
            ("r / ?", "Refresh / help"),
            ("q / Ctrl+C", "Exit"),
        ]
    };
    let contextual = if inner.height < 6
        && app.current_tab == CurrentTab::Software
        && !app.details_open
        && !app.has_modal()
    {
        vec![
            ("↑/k ↓/j", "Select entry"),
            ("g/G PgUp/Dn", "First/last or page"),
            ("Enter / m", "Details / manage"),
            ("f / s", "Missing filter / scan"),
        ]
    } else {
        shortcuts::contextual(app)
    };
    for (area, entries) in [(cols[0], global), (cols[1], contextual)] {
        let lines = entries
            .iter()
            .take(inner.height as usize)
            .map(|(key, label)| {
                Line::from(vec![
                    Span::styled(format!("[{key}] "), Style::default().fg(theme::KEY)),
                    Span::styled(label.to_string(), Style::default().fg(theme::MUTED)),
                ])
            })
            .collect::<Vec<_>>();
        frame.render_widget(Paragraph::new(lines), area);
    }
}
