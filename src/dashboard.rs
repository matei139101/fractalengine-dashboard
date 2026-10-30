use std::{io, panic, rc::Rc, sync::{RwLock}, time::Duration};
use fractalengine::{LifeCycleHook, LogSeverity, Service, ServiceRegistry, log};
use ratatui::{Frame, Terminal, crossterm::{event::{self, Event, KeyCode, KeyEventKind}, execute, terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode}}, layout::{Constraint, Direction, Layout, Rect}, prelude::CrosstermBackend, style::{Color, Style}, text::Line, widgets::{Block, Borders, List, ListDirection, ListItem, Tabs}};

pub struct DashboardService {
    name: String,
    terminal: RwLock<Terminal<CrosstermBackend<io::Stdout>>>,
    selected_tab: RwLock<usize>,
}

impl DashboardService {
    pub fn new() -> Rc<Self> {
        let terminal = Terminal::new(CrosstermBackend::new(io::stdout())).unwrap();

        let dashboard_service = Self {
            name: "DashboardService".to_string(),
            terminal: RwLock::new(terminal),
            selected_tab: 0.into(),
        };

        Rc::new(dashboard_service)
    }

    pub fn register(self_ptr: Rc<Self>, service_registry: &mut ServiceRegistry) {
        service_registry.register_service(self_ptr.clone());
        service_registry.register_lifecycled_service(self_ptr.clone());
    }

    fn handle_input(&self) {
        while event::poll(Duration::ZERO).unwrap_or(false) {
            if let Ok(Event::Key(key)) = event::read() {
                if key.kind == KeyEventKind::Press && key.code == KeyCode::Char('q') {
                    // Restore the terminal first, or the shell is left in raw mode.
                    ratatui::restore();
                    std::process::exit(0);
                }
            }
        }
    }

    /// Draws the dashboard to the terminal.
    fn draw_terminal(&self) {
        self.handle_input();
        self.terminal
            .write()
            .expect("Program failed to writelock the terminal for logging...")
            .draw(|frame| {
                let layout = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Length(3), Constraint::Fill(1)])
                    .split(frame.area());

                let selected_tab = self.selected_tab.read().unwrap_or_else(|_| {
                    log!(
                        Self,
                        Critical,
                        "Failed to readlock selected dashboard tab..."
                    );
                    panic!()
                });

                frame.render_widget(
                    Tabs::new(vec!["Logs", "Stats"])
                        .select(*selected_tab)
                        .block(Block::default().borders(Borders::ALL)),
                    layout[0],
                );

                match *selected_tab {
                    0 => self.render_logs(frame, layout[1]),
                    1 => {},
                    _ => {}
                }
            })
            .unwrap();
    }

    /// Draws the logs to the terminal.
    fn render_logs(&self, frame: &mut Frame, layout: Rect) {
        let mut logs = fractalengine::DEBUGGER.get_logs();
        logs.reverse();

        let items: Vec<ListItem> = logs
            .iter()
            .map(|log| {
                let color = match log.severity {
                    LogSeverity::Info => Color::Gray,
                    LogSeverity::Minor => Color::Green,
                    LogSeverity::Major => Color::Yellow,
                    LogSeverity::Critical => Color::Red,
                };
                ListItem::new(Line::styled(
                        format!("[{:?}] {}", log.severity, log.message),
                        Style::default().fg(color),
                        ))
            })
        .collect();

        frame.render_widget(
            List::new(items)
                .direction(ListDirection::BottomToTop)
                .block(Block::default().borders(Borders::ALL).title("Logs")),
            layout,
        );
    }
}

impl Service for DashboardService {
    fn get_name(&self) -> &str {
        &self.name
    }
}

impl LifeCycleHook for DashboardService {
    fn init(&self) {
        let default_hook = panic::take_hook();

        panic::set_hook(Box::new(move |info| {
            let _ = disable_raw_mode();
            let _ = execute!(io::stdout(), LeaveAlternateScreen);

            default_hook(info);
        }));

        enable_raw_mode().unwrap();
        execute!(std::io::stdout(), EnterAlternateScreen).unwrap();
    }

    fn update(&self) {
        self.draw_terminal();
    }

    fn cleaup(&self) {
        disable_raw_mode().unwrap();
        execute!(std::io::stdout(), LeaveAlternateScreen).unwrap();
    }
}
