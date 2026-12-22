//! InstallMon TUI - Terminal User Interface powered by Ratatui & Crossterm.

pub mod app;
pub mod ui;

use anyhow::Result;
use crossterm::{
    event::{self, Event as CEvent, KeyCode, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;

use app::App;
use installmon_database::Database;

pub fn run_tui(db: Database) -> Result<()> {
    run_tui_app(App::new(db))
}

pub fn run_tui_with_scope(db: Database, is_system: bool) -> Result<()> {
    run_tui_app(App::with_scope(db, is_system))
}

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
    }
}

fn run_tui_app(mut app: App) -> Result<()> {
    // Load data before taking over the terminal, so errors leave the shell usable.
    app.refresh()?;
    enable_raw_mode()?;
    let _guard = TerminalGuard;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    run_loop(&mut terminal, &mut app)
}

fn run_loop<B: ratatui::backend::Backend>(terminal: &mut Terminal<B>, app: &mut App) -> Result<()> {
    loop {
        terminal.draw(|f| ui::render(f, app))?;

        if event::poll(std::time::Duration::from_millis(200))? {
            if let CEvent::Key(key) = event::read()? {
                // Ignore key release events
                if key.kind == event::KeyEventKind::Release {
                    continue;
                }

                // Global quit
                if (key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL))
                    || (key.code == KeyCode::Char('q') && !app.has_modal())
                {
                    return Ok(());
                }

                app.handle_key(key.code);
            }
        }
    }
}
