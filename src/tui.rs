//! Tampilan terminal interaktif.

use std::env;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
    MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Block, Clear, List, ListState, Paragraph, Row, Table, TableState, Wrap};
use ratatui::{DefaultTerminal, Frame};

use crate::clean;
use crate::report::{self, Report};
use crate::scan::{self, human, Level, Target, Total};

const PINK: Color = Color::Rgb(0xFF, 0x4F, 0xA3);
const BACK: Color = Color::Rgb(0x0F, 0x11, 0x17);
const GROUPS: [&str; 6] = [
    "Semua",
    "Sementara",
    "Browser",
    "Windows",
    "Developer",
    "Recycle Bin",
];
const SPINNER: [&str; 4] = ["◐", "◓", "◑", "◒"];

struct Item {
    target: Target,
    total: Total,
    checked: bool,
}

pub enum Message {
    Found(Target, Total),
    Scanned,
    Cleaned(String),
}

#[derive(Default)]
pub struct App {
    items: Vec<Item>,
    group: ListState,
    table: TableState,
    pub busy: bool,
    pub tick: usize,
    status: String,
    /// Teks yang sedang diketik di jendela konfirmasi.
    confirm: Option<String>,
    group_area: Rect,
    table_area: Rect,
    scan_button: Rect,
    clean_button: Rect,
    pub quit: bool,
}

fn group_of(name: &str) -> &'static str {
    if name.starts_with("File sementara") {
        "Sementara"
    } else if name.starts_with("Recycle") {
        "Recycle Bin"
    } else if name.starts_with("Chrome") || name.starts_with("Edge") || name.contains("Firefox") {
        "Browser"
    } else if name.contains("Windows") || name.contains("gambar") {
        "Windows"
    } else {
        "Developer"
    }
}

fn color(level: Level) -> Color {
    match level {
        Level::Aman => Color::Rgb(0x3D, 0xDC, 0x97),
        Level::HatiHati => Color::Rgb(0xFF, 0xC8, 0x57),
        Level::RisikoTinggi => Color::Rgb(0xFF, 0x4D, 0x4D),
        Level::Terkunci => Color::Rgb(0x7A, 0x80, 0x90),
    }
}

fn scan_all(sender: &Sender<Message>) {
    if let (Some(local), Some(windows)) = (env::var_os("LOCALAPPDATA"), env::var_os("SystemRoot")) {
        let local = PathBuf::from(local);
        let drives = [PathBuf::from("C:\\"), PathBuf::from("D:\\")];
        let mut targets = scan::known_targets(&local, &PathBuf::from(windows), &drives);
        if let Some(home) = env::var_os("USERPROFILE") {
            targets.extend(scan::dev_targets(&local, &PathBuf::from(home)));
        }
        for target in targets {
            let total = scan::measure(&target);
            let _ = sender.send(Message::Found(target, total));
        }
    }
    let _ = sender.send(Message::Scanned);
}

impl App {
    /// Aplikasi baru yang langsung mulai memindai.
    pub fn start() -> (Self, Sender<Message>, Receiver<Message>) {
        let (sender, receiver) = mpsc::channel();
        let mut app = Self::default();
        app.group.select(Some(0));
        app.table.select(Some(0));
        app.start_scan(&sender);
        (app, sender, receiver)
    }

    fn visible(&self) -> Vec<usize> {
        let group = GROUPS[self.group.selected().unwrap_or(0)];
        (0..self.items.len())
            .filter(|&i| group == "Semua" || group_of(&self.items[i].target.name) == group)
            .collect()
    }

    fn selected_bytes(&self) -> u64 {
        self.items
            .iter()
            .filter(|i| i.checked)
            .map(|i| i.total.bytes)
            .sum()
    }

    fn start_scan(&mut self, sender: &Sender<Message>) {
        self.items.clear();
        self.busy = true;
        self.status = "Memindai...".into();
        let sender = sender.clone();
        thread::spawn(move || scan_all(&sender));
    }

    fn start_clean(&mut self, sender: &Sender<Message>) {
        let targets: Vec<Target> = self
            .items
            .iter()
            .filter(|i| i.checked)
            .map(|i| i.target.clone())
            .collect();
        self.busy = true;
        self.status = "Membersihkan...".into();
        let sender = sender.clone();
        thread::spawn(move || {
            let free_before = report::free_space();
            let rows = targets
                .iter()
                .map(|t| {
                    let out = clean::delete_safe(t, t.name.starts_with("File sementara"));
                    (t.name.clone(), out.files, out.bytes, out.skipped)
                })
                .collect();
            let report = Report {
                technician: String::new(),
                customer: String::new(),
                rows,
                free_before,
                free_after: report::free_space(),
            };
            let text = match report.save() {
                Ok(path) => format!("Selesai. Laporan: {}", path.display()),
                Err(error) => format!("Selesai, tetapi {error}"),
            };
            let _ = sender.send(Message::Cleaned(text));
        });
    }

    pub fn receive(&mut self, receiver: &Receiver<Message>, sender: &Sender<Message>) {
        while let Ok(message) = receiver.try_recv() {
            match message {
                Message::Found(target, total) => self.items.push(Item {
                    checked: target.level == Level::Aman,
                    target,
                    total,
                }),
                Message::Scanned => {
                    self.busy = false;
                    if self.status == "Memindai..." {
                        self.status = "Pemindaian selesai.".into();
                    }
                }
                Message::Cleaned(text) => {
                    self.start_scan(sender);
                    self.status = text;
                }
            }
        }
    }

    /// Hanya lokasi Aman yang bisa dicentang.
    fn toggle(&mut self, row: usize) {
        if let Some(&index) = self.visible().get(row) {
            let item = &mut self.items[index];
            if item.target.level == Level::Aman {
                item.checked = !item.checked;
            } else {
                self.status = "Hanya kategori Aman yang bisa dibersihkan dari sini.".into();
            }
        }
    }

    fn move_row(&mut self, step: isize) {
        let last = self.visible().len().saturating_sub(1);
        let row = self
            .table
            .selected()
            .unwrap_or(0)
            .saturating_add_signed(step);
        self.table.select(Some(row.min(last)));
    }

    fn move_group(&mut self, index: usize) {
        self.group.select(Some(index % GROUPS.len()));
        self.table = TableState::default().with_selected(0);
    }

    fn ask_clean(&mut self) {
        if !self.busy && self.items.iter().any(|i| i.checked) {
            self.confirm = Some(String::new());
        }
    }

    pub fn key(&mut self, key: KeyEvent, sender: &Sender<Message>) {
        if let Some(mut typed) = self.confirm.take() {
            match key.code {
                KeyCode::Esc => return,
                KeyCode::Enter if typed == "YA" => return self.start_clean(sender),
                KeyCode::Backspace => {
                    typed.pop();
                }
                KeyCode::Char(c) => typed.push(c.to_ascii_uppercase()),
                _ => {}
            }
            self.confirm = Some(typed);
            return;
        }
        let group = self.group.selected().unwrap_or(0);
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc if !self.busy => self.quit = true,
            KeyCode::Up => self.move_row(-1),
            KeyCode::Down => self.move_row(1),
            KeyCode::Left => self.move_group(group + GROUPS.len() - 1),
            KeyCode::Right | KeyCode::Tab => self.move_group(group + 1),
            KeyCode::Char(' ') if !self.busy => self.toggle(self.table.selected().unwrap_or(0)),
            KeyCode::Char('p') if !self.busy => self.start_scan(sender),
            KeyCode::Char('b') => self.ask_clean(),
            _ => {}
        }
    }

    pub fn mouse(&mut self, mouse: MouseEvent, sender: &Sender<Message>) {
        if self.confirm.is_some() {
            return;
        }
        let at = Position::new(mouse.column, mouse.row);
        match mouse.kind {
            MouseEventKind::ScrollUp => self.move_row(-1),
            MouseEventKind::ScrollDown => self.move_row(1),
            MouseEventKind::Down(MouseButton::Left) => {
                if self.group_area.contains(at) {
                    let row = usize::from(at.y.saturating_sub(self.group_area.y + 1));
                    if row < GROUPS.len() {
                        self.move_group(row);
                    }
                } else if self.table_area.contains(at) && !self.busy {
                    // Baris pertama tabel ada di bawah garis tepi dan judul kolom.
                    if let Some(row) = at.y.checked_sub(self.table_area.y + 2) {
                        let row = usize::from(row) + self.table.offset();
                        if row < self.visible().len() {
                            self.table.select(Some(row));
                            self.toggle(row);
                        }
                    }
                } else if self.scan_button.contains(at) && !self.busy {
                    self.start_scan(sender);
                } else if self.clean_button.contains(at) {
                    self.ask_clean();
                }
            }
            _ => {}
        }
    }

    pub fn draw(&mut self, frame: &mut Frame) {
        let base = Style::new().bg(BACK).fg(Color::White);
        frame.render_widget(Block::new().style(base), frame.area());
        let [top, middle, detail, bottom] = Layout::vertical([
            Constraint::Length(2),
            Constraint::Min(6),
            Constraint::Length(4),
            Constraint::Length(2),
        ])
        .areas(frame.area());
        let [left, right] =
            Layout::horizontal([Constraint::Length(18), Constraint::Min(30)]).areas(middle);
        self.group_area = left;
        self.table_area = right;

        let spin = if self.busy {
            SPINNER[self.tick % SPINNER.len()]
        } else {
            "◆"
        };
        let title = format!("{spin} MASSBIT v{}", env!("CARGO_PKG_VERSION"));
        frame.render_widget(Paragraph::new(title.fg(PINK).bold()), top);

        let panel = |name| {
            Block::bordered()
                .title(name)
                .border_style(Style::new().fg(PINK))
        };
        let highlight = Style::new().bg(PINK).fg(BACK);
        let groups = List::new(GROUPS)
            .block(panel("Kategori"))
            .highlight_style(highlight);
        frame.render_stateful_widget(groups, left, &mut self.group);

        let visible = self.visible();
        let largest = visible
            .iter()
            .map(|&i| self.items[i].total.bytes)
            .max()
            .unwrap_or(0)
            .max(1);
        let rows: Vec<Row> = visible
            .iter()
            .map(|&i| {
                let item = &self.items[i];
                let mark = match (item.target.level, item.checked) {
                    (Level::Aman, true) => "▣",
                    (Level::Aman, false) => "▢",
                    _ => "·",
                };
                let bar = "█".repeat((item.total.bytes * 10 / largest) as usize);
                Row::new([
                    Line::from(format!("{mark} {}", item.target.name)),
                    Line::from(human(item.total.bytes)).right_aligned(),
                    Line::from(bar.fg(PINK)),
                    Line::from(item.target.level.label().fg(color(item.target.level))),
                ])
            })
            .collect();
        let widths = [
            Constraint::Min(20),
            Constraint::Length(10),
            Constraint::Length(10),
            Constraint::Length(10),
        ];
        let table = Table::new(rows, widths)
            .header(Row::new(["Lokasi", "Ukuran", "", "Tingkat"]).bold())
            .block(panel("Temuan"))
            .row_highlight_style(Style::new().bg(Color::Rgb(0x2A, 0x1B, 0x2B)));
        frame.render_stateful_widget(table, right, &mut self.table);

        let info = self
            .table
            .selected()
            .and_then(|row| visible.get(row))
            .map(|&i| {
                let item = &self.items[i];
                format!(
                    "{}\n{} file, {} tidak terbaca",
                    item.target.path.display(),
                    item.total.files,
                    item.total.failed
                )
            })
            .unwrap_or_default();
        let info = Paragraph::new(info)
            .block(panel("Detail"))
            .wrap(Wrap { trim: true });
        frame.render_widget(info, detail);

        let [status, buttons] =
            Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(bottom);
        let text = format!(
            "Akan lega: {}   {}",
            human(self.selected_bytes()),
            self.status
        );
        frame.render_widget(Paragraph::new(text), status);
        let [scan_button, _, clean_button, help] = Layout::horizontal([
            Constraint::Length(13),
            Constraint::Length(1),
            Constraint::Length(17),
            Constraint::Min(0),
        ])
        .areas(buttons);
        self.scan_button = scan_button;
        self.clean_button = clean_button;
        frame.render_widget(Paragraph::new(" [P] Pindai ").style(highlight), scan_button);
        frame.render_widget(
            Paragraph::new(" [B] Bersihkan ").style(highlight),
            clean_button,
        );
        frame.render_widget(Paragraph::new("  ↑↓ ←→ Spasi  [Q] Keluar").dim(), help);

        if let Some(typed) = &self.confirm {
            let area = frame.area();
            let width = area.width.min(54);
            let height = area.height.min(8);
            let popup = Rect::new(
                area.x + (area.width - width) / 2,
                area.y + (area.height - height) / 2,
                width,
                height,
            );
            let text = format!(
                "{} akan dihapus PERMANEN.\nTutup browser dulu.\n\nKetik YA lalu Enter (Esc batal): {typed}",
                human(self.selected_bytes())
            );
            frame.render_widget(Clear, popup);
            frame.render_widget(
                Paragraph::new(text)
                    .style(base)
                    .block(panel("Konfirmasi"))
                    .wrap(Wrap { trim: true }),
                popup,
            );
        }
    }
}

fn event_loop(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let (mut app, sender, receiver) = App::start();
    while !app.quit {
        app.receive(&receiver, &sender);
        terminal.draw(|frame| app.draw(frame))?;
        app.tick = app.tick.wrapping_add(1);
        if event::poll(Duration::from_millis(120))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => app.key(key, &sender),
                Event::Mouse(mouse) => app.mouse(mouse, &sender),
                _ => {}
            }
        }
    }
    Ok(())
}

pub fn run() -> io::Result<()> {
    let mut terminal = ratatui::init();
    let result =
        execute!(io::stdout(), EnableMouseCapture).and_then(|()| event_loop(&mut terminal));
    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hanya_aman_yang_bisa_dicentang() {
        let mut app = App::default();
        app.items.push(Item {
            target: Target {
                level: Level::HatiHati,
                name: "Recycle Bin C".into(),
                path: PathBuf::new(),
                prefix: None,
            },
            total: Total::default(),
            checked: false,
        });
        app.toggle(0);
        assert!(!app.items[0].checked);
        assert_eq!(group_of("Recycle Bin C"), "Recycle Bin");
    }
}
