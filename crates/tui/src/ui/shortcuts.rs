//! One shortcut list feeds the persistent command panel and the help overlay.
use crate::app::{App, CurrentTab, InventoryDialog, ServiceDialog};

pub type Shortcut = (&'static str, &'static str);
pub const GLOBAL: [Shortcut; 6] = [
    ("Tab / 1–6", "Categories"),
    ("Shift+Tab", "Previous category"),
    ("/", "Search inventory"),
    ("r", "Refresh data"),
    ("?", "All shortcuts"),
    ("q / Ctrl+C", "Exit"),
];

pub fn contextual(app: &App) -> Vec<Shortcut> {
    if app.search_backup.is_some() {
        return vec![
            ("Type", "Filter names / paths"),
            ("Enter", "Apply search"),
            ("Esc", "Cancel search"),
        ];
    }
    if let Some(dialog) = &app.inventory_dialog {
        return match dialog {
            InventoryDialog::Choose(_) => vec![
                ("k / Esc", "Keep entry"),
                ("r", "Recheck path"),
                ("l", "Relink executable"),
                ("d", "Forget missing entry"),
            ],
            InventoryDialog::Relink(_, _) => vec![
                ("Type", "New executable path"),
                ("Enter", "Confirm relink"),
                ("Esc", "Back"),
            ],
            InventoryDialog::Forget(_) => vec![("y", "Confirm forgetting"), ("n / Esc", "Cancel")],
        };
    }
    if let Some(dialog) = &app.service_dialog {
        return match dialog {
            ServiceDialog::Choose(_) => vec![
                ("↑/k ↓/j", "Select action"),
                ("g / G", "First / last"),
                ("Enter", "Review action"),
                ("Esc", "Cancel"),
            ],
            ServiceDialog::Confirm(_) => vec![("y", "Confirm action"), ("n / Esc", "Back")],
        };
    }
    if app.details_open {
        if app.current_tab == CurrentTab::Service {
            return vec![
                ("↑/k ↓/j", "Scroll details"),
                ("PgUp/PgDn", "Page details"),
                ("v / Esc", "Back to actions"),
            ];
        }
        let mut keys = vec![
            ("↑/k ↓/j", "Select record"),
            ("PgUp/PgDn", "Scroll details"),
            ("Enter / Esc", "Back to list"),
        ];
        if app.current_tab == CurrentTab::Software {
            keys.push(("m", "Manage selected entry"));
        } else {
            keys.push(("g / G", "First / last record"));
        }
        return keys;
    }
    match app.current_tab {
        CurrentTab::Software => vec![
            ("↑/k ↓/j", "Select entry"),
            ("g/G PgUp/Dn", "First/last or page"),
            ("Enter", "Open details"),
            ("m", "Manage selected entry"),
            ("f", "All / missing entries"),
            ("s", "Scan executables"),
        ],
        CurrentTab::Sessions | CurrentTab::Events => vec![
            ("↑/k ↓/j", "Select record"),
            ("g / G", "First / last"),
            ("PgUp/PgDn", "Page records"),
            ("Enter", "Open details"),
        ],
        CurrentTab::Service => vec![
            ("↑/k ↓/j", "Select action"),
            ("g / G", "First / last"),
            ("Enter / m", "Review / action menu"),
            ("v", "Runtime details"),
        ],
        _ => vec![
            ("↑/k ↓/j", "Scroll report"),
            ("g / G", "Top / bottom"),
            ("PgUp/PgDn", "Page report"),
            ("2 / 5 / 6", "Inventory / health / service"),
        ],
    }
}
