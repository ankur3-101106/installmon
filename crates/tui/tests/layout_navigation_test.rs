use chrono::Utc;
use crossterm::event::KeyCode;
use installmon_core::{
    event::{Event, EventType},
    provenance::InstallationScope,
};
use installmon_database::{Database, SoftwareRecord};
use installmon_tui::{
    app::{App, CurrentTab, InventoryDialog, ServiceDialog},
    ui,
};
use ratatui::{backend::TestBackend, Terminal};
use uuid::Uuid;

fn fixture() -> App {
    let db = Database::in_memory().unwrap();
    for index in 0..60 {
        db.insert_software(&SoftwareRecord {
            id: Uuid::new_v4(), name: format!("tool-{index:02}"), display_name: None,
            primary_binary_path: Some(if index == 0 { "/bin/sh".into() } else {
                std::env::temp_dir().join(format!("installmon-absent-{}", Uuid::new_v4()))
            }), scope: InstallationScope::User, discovered_at: Utc::now(), last_seen_at: Utc::now(),
            metadata: serde_json::json!({"description": "example metadata", "nested": {"source": "fixture"}}),
        }).unwrap();
        db.insert_event(
            &Event::builder(EventType::FileCreate, format!("/tmp/example-{index:02}")).build(),
        )
        .unwrap();
    }
    let mut app = App::with_scope(db, false);
    app.refresh().unwrap();
    app
}

fn screen(app: &App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| ui::render(frame, app)).unwrap();
    let buffer = terminal.backend().buffer();
    (0..height)
        .map(|y| {
            (0..width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn every_view_keeps_navigation_and_footer_visible_at_supported_sizes() {
    let mut app = fixture();
    for (width, height) in [(72, 20), (80, 24), (100, 30), (140, 45)] {
        for tab in [
            CurrentTab::Dashboard,
            CurrentTab::Software,
            CurrentTab::Sessions,
            CurrentTab::Events,
            CurrentTab::Audit,
            CurrentTab::Service,
        ] {
            app.current_tab = tab;
            let text = screen(&app, width, height);
            assert!(
                text.contains("6 Service"),
                "navigation clipped at {width}x{height}:\n{text}"
            );
            assert!(text.contains("q quit"), "footer clipped: {text}");
            assert!(text.contains("User scope"));
        }
    }
}

#[test]
fn selected_rows_remain_visible_when_scrolling_long_lists() {
    let mut app = fixture();
    app.current_tab = CurrentTab::Software;
    app.handle_key(KeyCode::End);
    assert_eq!(app.selected_software, 59);
    assert!(screen(&app, 80, 24).contains("> tool-59"));
    app.handle_key(KeyCode::Home);
    assert_eq!(app.selected_software, 0);
    app.current_tab = CurrentTab::Events;
    app.handle_key(KeyCode::End);
    let selected_path = app.events_list[59].executable_path.display().to_string();
    assert!(screen(&app, 80, 24).contains(&selected_path));
}

#[test]
fn search_and_missing_filter_manage_the_visible_record() {
    let mut app = fixture();
    app.current_tab = CurrentTab::Software;
    app.handle_key(KeyCode::Char('f'));
    assert_eq!(app.visible_software().len(), 59);
    app.handle_key(KeyCode::Char('/'));
    for ch in "tool-42".chars() {
        app.handle_key(KeyCode::Char(ch));
    }
    assert!(app.has_modal());
    app.handle_key(KeyCode::Enter);
    assert!(!app.has_modal());
    assert_eq!(app.visible_software().len(), 1);
    app.handle_key(KeyCode::Char('m'));
    assert!(
        matches!(&app.inventory_dialog, Some(InventoryDialog::Choose(sw)) if sw.name == "tool-42")
    );
    app.handle_key(KeyCode::Esc);
    app.handle_key(KeyCode::Char('/'));
    app.handle_key(KeyCode::Char('q'));
    assert!(app.has_modal());
    app.handle_key(KeyCode::Esc);
    assert_eq!(app.software_query, "tool-42");
    assert_eq!(app.visible_software().len(), 1);
}

#[test]
fn compact_details_replace_the_list_and_wide_details_share_the_screen() {
    let mut app = fixture();
    app.current_tab = CurrentTab::Software;
    app.handle_key(KeyCode::Enter);
    let compact = screen(&app, 80, 24);
    assert!(compact.contains("Software details"));
    assert!(
        !compact.contains("Recorded path"),
        "compact view must not squeeze in a second panel"
    );
    let wide = screen(&app, 140, 40);
    assert!(wide.contains("Recorded path"));
    assert!(wide.contains("Software details"));
    app.handle_key(KeyCode::Esc);
    assert!(screen(&app, 80, 24).contains("Recorded path"));
}

#[test]
fn service_actions_are_local_and_confirmation_can_be_cancelled() {
    let mut app = fixture();
    let before = app.service_status.details.clone();
    for tab in [
        CurrentTab::Dashboard,
        CurrentTab::Software,
        CurrentTab::Sessions,
        CurrentTab::Events,
        CurrentTab::Audit,
    ] {
        app.current_tab = tab;
        for key in ['i', 'I', 'S', 'R', 'b', 'e', 'u'] {
            app.handle_key(KeyCode::Char(key));
        }
        assert!(app.service_dialog.is_none());
        assert_eq!(app.service_status.details, before);
        assert!(!ui::context_keys(&app).contains("Svc"));
    }
    app.current_tab = CurrentTab::Service;
    app.handle_key(KeyCode::Enter);
    assert!(matches!(app.service_dialog, Some(ServiceDialog::Choose(0))));
    for _ in 0..5 {
        app.handle_key(KeyCode::Down);
    }
    app.handle_key(KeyCode::Enter);
    assert!(screen(&app, 80, 24).contains("Remove service setup?"));
    assert!(screen(&app, 80, 24).contains("database is kept"));
    app.handle_key(KeyCode::Char('n'));
    app.handle_key(KeyCode::Esc);
    assert!(app.service_dialog.is_none());
    assert_eq!(app.service_status.details, before);
}

#[test]
fn help_is_contextual_and_fits_a_standard_terminal() {
    let mut app = fixture();
    app.current_tab = CurrentTab::Software;
    app.handle_key(KeyCode::Char('?'));
    let text = screen(&app, 80, 24);
    assert!(text.contains("Close help"));
    assert!(text.contains("m manage selected entry"));
    assert!(!text.contains("Setup & start"));
    app.handle_key(KeyCode::Esc);
    assert!(!app.showing_help);
}

#[test]
fn paging_long_details_stops_at_content_and_navigation_resets_scroll() {
    let mut app = fixture();
    app.current_tab = CurrentTab::Software;
    app.handle_key(KeyCode::Enter);
    let first = screen(&app, 80, 24);
    for _ in 0..100 {
        app.handle_key(KeyCode::PageDown);
    }
    assert!(app.detail_scroll <= app.detail_scroll_limit.get());
    let text = screen(&app, 80, 24);
    assert!(
        text.contains("fixture"),
        "last page must remain visible: {text}"
    );
    app.handle_key(KeyCode::PageUp);
    assert_ne!(
        screen(&app, 80, 24),
        text,
        "one PageUp should leave the last page"
    );
    assert_ne!(first, text);
    app.handle_key(KeyCode::Tab);
    assert_eq!(app.current_tab, CurrentTab::Sessions);
    assert_eq!(app.detail_scroll, 0);
    assert!(!app.details_open);
}

#[test]
fn undersized_terminals_render_guidance_without_panicking() {
    let app = fixture();
    for (width, height) in [(0, 0), (20, 5), (71, 19)] {
        let text = screen(&app, width, height);
        if width == 71 {
            assert!(text.contains("Resize the terminal"));
        }
    }
}

#[test]
fn header_uses_selected_scope_not_process_privilege() {
    let mut app = fixture();
    app.is_system = true;
    app.capabilities.is_root = false;
    assert!(screen(&app, 80, 24).contains("System scope"));
}

#[test]
fn overview_gives_a_next_step_and_uses_database_totals() {
    let mut app = fixture();
    let overview = screen(&app, 80, 24);
    assert!(overview.contains("NEXT STEP"));
    assert!(overview.contains("60 recorded"));
    assert!(overview.contains("59 missing"));
    if std::env::var_os("INSTALLMON_PREVIEW").is_some() {
        for tab in [
            CurrentTab::Dashboard,
            CurrentTab::Software,
            CurrentTab::Service,
        ] {
            app.current_tab = tab;
            println!("\n{}\n", screen(&app, 80, 24));
        }
    }
}

#[test]
fn long_inventory_paths_do_not_hide_confirmation_choices() {
    let mut app = fixture();
    let mut sw = app.software_list[1].clone();
    sw.name = "long-name-".repeat(20);
    sw.primary_binary_path = Some(format!("/tmp/{}/tool", "nested/".repeat(100)).into());
    app.inventory_dialog = Some(InventoryDialog::Forget(sw));
    let text = screen(&app, 72, 20);
    assert!(text.contains("y  Confirm"));
    assert!(text.contains("Cancel"));
}

#[test]
fn setup_and_standalone_do_not_spawn_another_reported_running_daemon() {
    let mut app = fixture();
    app.current_tab = CurrentTab::Service;
    app.service_status.state = installmon_platform::ServiceState::Running;
    for selected in [0, 4] {
        app.service_dialog = Some(ServiceDialog::Choose(selected));
        app.handle_key(KeyCode::Enter);
        app.handle_key(KeyCode::Char('y'));
        assert!(app.service_dialog.is_none());
        assert!(app
            .status_message
            .as_ref()
            .unwrap()
            .0
            .contains("already running"));
    }
}
