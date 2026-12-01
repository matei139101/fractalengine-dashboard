use fractalengine::{Capabilities, LifeCycleHook, Log, LogSeverity, Service, log};
use ratatui::{
    Frame, Terminal,
    crossterm::{
        event::{self, Event, KeyCode, KeyEventKind},
        execute,
        terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
    },
    layout::{Constraint, Direction, Layout, Rect},
    prelude::CrosstermBackend,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Cell, List, ListDirection, ListItem, Row, Table, Tabs},
};
use std::{io, panic, rc::Rc, sync::RwLock, time::Duration};

pub struct DashboardService {
    name: String,
    terminal: RwLock<Terminal<CrosstermBackend<io::Stdout>>>,
    selected_tab: RwLock<usize>,
}

impl DashboardService {
    fn handle_input(&self, tab_count: usize) {
        while event::poll(Duration::ZERO).unwrap_or(false) {
            if let Ok(Event::Key(key)) = event::read() {
                if key.kind != KeyEventKind::Press {
                    continue;
                }

                match key.code {
                    KeyCode::Char('q') => {
                        ratatui::restore();
                        std::process::exit(0);
                    }

                    KeyCode::Tab => {
                        if let Ok(mut selected_tab) = self.selected_tab.write() {
                            *selected_tab = (*selected_tab + 1) % tab_count;
                        }
                    }

                    KeyCode::BackTab => {
                        if let Ok(mut selected_tab) = self.selected_tab.write() {
                            *selected_tab = (*selected_tab + tab_count - 1) % tab_count;
                        }
                    }

                    _ => {}
                }
            }
        }
    }

    /// Draws the dashboard to the terminal.
    fn draw_terminal(&self) {
        let logs = fractalengine::DEBUGGER.get_logs();
        let statistics = fractalengine::DEBUGGER.get_statistics();
        let mut statistics: Vec<_> = statistics.into_iter().collect();
        statistics.sort_by(|a, b| a.name.cmp(&b.name));

        let mut sections = std::collections::BTreeSet::new();

        for statistic in &statistics {
            sections.insert(statistic.section.clone());
        }

        let mut tabs = vec!["Logs".to_string()];
        tabs.extend(sections);

        self.handle_input(tabs.len());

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
                    Tabs::new(tabs.clone())
                        .select(*selected_tab)
                        .block(Block::default().borders(Borders::ALL)),
                    layout[0],
                );

                match *selected_tab {
                    0 => self.render_logs(frame, layout[1], logs),
                    index if index < tabs.len() => {
                        let section = &tabs[index];
                        let section_statistics: Vec<_> = statistics
                            .iter()
                            .filter(|stat| stat.section == *section)
                            .collect();

                        self.render_statistics(frame, layout[1], section_statistics);
                    }
                    _ => {}
                }
            })
            .unwrap();
    }

    /// Draws the logs to the terminal.
    fn render_logs(&self, frame: &mut Frame, layout: Rect, mut logs: Vec<Log>) {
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

    fn render_statistics(
        &self,
        frame: &mut Frame,
        area: Rect,
        statistics: Vec<&fractalengine::Statistic>,
    ) {
        let rows = statistics.iter().map(|stat| {
            Row::new(vec![
                Cell::from(stat.name.clone()),
                Cell::from(stat.value.clone()),
            ])
        });

        let table = Table::new(
            rows,
            [Constraint::Percentage(50), Constraint::Percentage(50)],
        )
        .header(Row::new(vec!["Name", "Value"]).style(Style::default().bold()))
        .block(Block::default().title("Statistics").borders(Borders::ALL));

        frame.render_widget(table, area);
    }
}

impl Default for DashboardService {
    fn default() -> Self {
        let terminal = Terminal::new(CrosstermBackend::new(io::stdout())).unwrap();

        Self {
            name: "DashboardService".to_string(),
            terminal: RwLock::new(terminal),
            selected_tab: 0.into(),
        }
    }
}

impl Service for DashboardService {
    fn get_name(&self) -> &str {
        &self.name
    }

    fn capabilities(self_ptr: Rc<Self>) -> Capabilities
    where
        Self: Sized + 'static,
    {
        Capabilities::default().lifecycle(self_ptr)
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
