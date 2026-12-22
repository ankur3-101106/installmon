use chrono::Utc;
use crossterm::event::KeyCode;
use installmon_core::provenance::InstallationScope;
use installmon_database::{Database, SoftwareRecord};
use installmon_tui::app::{App, CurrentTab, InventoryDialog};
use ratatui::{backend::TestBackend, Terminal};
use uuid::Uuid;

fn app() -> App {
    let db = Database::in_memory().unwrap();
    let path = std::env::temp_dir().join(format!("installmon-absent-{}", Uuid::new_v4()));
    db.insert_software(&SoftwareRecord {
        id: Uuid::new_v4(),
        name: "stale-example".into(),
        display_name: None,
        primary_binary_path: Some(path),
        scope: InstallationScope::User,
        discovered_at: Utc::now(),
        last_seen_at: Utc::now(),
        metadata: serde_json::json!({}),
    })
    .unwrap();
    let mut app = App::with_scope(db, false);
    app.refresh().unwrap();
    app.current_tab = CurrentTab::Software;
    app
}

#[test]
fn keep_and_cancel_leave_inventory_unchanged() {
    let mut app = app();
    app.handle_key(KeyCode::Char('m'));
    assert!(matches!(
        app.inventory_dialog,
        Some(InventoryDialog::Choose(_))
    ));
    app.handle_key(KeyCode::Char('k'));
    assert!(app.inventory_dialog.is_none());
    app.handle_key(KeyCode::Char('m'));
    app.handle_key(KeyCode::Char('d'));
    app.handle_key(KeyCode::Char('n'));
    assert!(matches!(
        app.inventory_dialog,
        Some(InventoryDialog::Choose(_))
    ));
    app.handle_key(KeyCode::Esc);
    assert!(app.inventory_dialog.is_none());
    assert_eq!(app.db.count_software().unwrap(), 1);
}

#[test]
fn forgetting_requires_yes_and_clamps_selection_after_removal() {
    let mut app = app();
    app.handle_key(KeyCode::Char('m'));
    app.handle_key(KeyCode::Char('d'));
    app.handle_key(KeyCode::Enter);
    assert_eq!(app.db.count_software().unwrap(), 1);
    assert!(matches!(
        app.inventory_dialog,
        Some(InventoryDialog::Forget(_))
    ));
    let mut terminal = Terminal::new(TestBackend::new(140, 45)).unwrap();
    terminal
        .draw(|f| installmon_tui::ui::render(f, &app))
        .unwrap();
    let screen: String = terminal
        .backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(screen.contains("Forget this missing inventory record?"));
    assert!(screen.contains("y  Confirm"));
    app.handle_key(KeyCode::Char('y'));
    assert_eq!(app.db.count_software().unwrap(), 0);
    assert!(app.software_list.is_empty());
    assert_eq!(app.selected_software, 0);
}

#[test]
fn relink_input_accepts_q_and_escape_preserves_record() {
    let mut app = app();
    app.handle_key(KeyCode::Char('m'));
    app.handle_key(KeyCode::Char('l'));
    app.handle_key(KeyCode::Char('q'));
    assert!(
        matches!(&app.inventory_dialog, Some(InventoryDialog::Relink(_, input)) if input == "q")
    );
    app.handle_key(KeyCode::Esc);
    assert!(matches!(
        app.inventory_dialog,
        Some(InventoryDialog::Choose(_))
    ));
    assert_eq!(app.db.count_software().unwrap(), 1);
}
