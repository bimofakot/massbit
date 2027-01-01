//! Tampilan terminal interaktif.

mod pages;

use std::env;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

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

use crate::lang::{self, tr};
use crate::report::{self, Report};
use crate::scan::{self, human, Level, Target, Total};
use crate::{clean, full};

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
const TABS: [&str; 4] = ["Bersihkan", "Karantina", "Laporan", "File besar"];
const LOGO: [&str; 5] = [
    "█▄ ▄█  ▄▀▄  ▄▀▀  ▄▀▀  ██▄  █  ▀█▀",
    "█ ▀ █  █▀█  ▀▀▄  ▀▀▄  █▄█  █   █ ",
    "▀   ▀  ▀ ▀  ▀▀   ▀▀   ▀▀   ▀   ▀ ",
    "",
    "◆ massbimdev ◆",
];
const SPLASH: Duration = Duration::from_millis(1500);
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
    Listed(Vec<pages::Entry>),
}

enum Action {
    Clean,
    Purge(PathBuf),
    Quarantine(PathBuf),
}

impl Action {
    fn word(&self) -> &'static str {
        match self {
            Action::Clean => "YA",
            _ => "HAPUS",
        }
    }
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
    confirm: Option<(Action, String)>,
    page: usize,
    pages: pages::Pages,
    query: String,
    technician: String,
    customer: String,
    /// Nama yang sedang diketik: 't' teknisi, 'k' konsumen.
    naming: Option<char>,
    born: Option<Instant>,
    still: bool,
    searching: bool,
    tab_areas: [Rect; 4],
    group_area: Rect,
    table_area: Rect,
    buttons: [Rect; 2],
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
            if full::CANCEL.load(Ordering::Relaxed) {
                break;
            }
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
        let mut app = Self {
            born: Some(Instant::now()),
            ..Default::default()
        };
        app.group.select(Some(0));
        app.table.select(Some(0));
        app.start_scan(&sender);
        (app, sender, receiver)
    }

    fn visible(&self) -> Vec<usize> {
        let group = GROUPS[self.group.selected().unwrap_or(0)];
        (0..self.items.len())
            .filter(|&i| group == "Semua" || group_of(&self.items[i].target.name) == group)
            .filter(|&i| {
                let name = self.items[i].target.name.to_lowercase();
                name.contains(&self.query.to_lowercase())
            })
            .collect()
    }

    fn selected_bytes(&self) -> u64 {
        self.items
            .iter()
            .filter(|i| i.checked)
            .map(|i| i.total.bytes)
            .sum()
    }

    fn begin(&mut self, status: &str) {
        full::CANCEL.store(false, Ordering::Relaxed);
        self.busy = true;
        self.status = status.into();
    }

    fn ask(&mut self, action: Action) {
        self.confirm = Some((action, String::new()));
    }

    fn run_action(&mut self, action: Action, sender: &Sender<Message>) {
        let result = match action {
            Action::Clean => return self.start_clean(sender),
            Action::Purge(path) => clean::purge(&path),
            Action::Quarantine(path) => {
                let session = clean::drive_root(&path)
                    .join(clean::FOLDER)
                    .join(report::now().1);
                clean::quarantine(&path, &session).map(|_| {
                    self.pages.files.retain(|e| e.path.exists());
                })
            }
        };
        self.status = match result {
            Ok(()) => tr("Berhasil.").into(),
            Err(error) => format!("{}: {error}", tr("Gagal")),
        };
        if self.page == 1 {
            self.open_page(1);
        }
    }

    fn start_scan(&mut self, sender: &Sender<Message>) {
        self.items.clear();
        self.begin(tr("Memindai..."));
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
        self.begin(tr("Membersihkan..."));
        let sender = sender.clone();
        let technician = self.technician.clone();
        let customer = self.customer.clone();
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
                technician,
                customer,
                rows,
                free_before,
                free_after: report::free_space(),
            };
            let text = match report.save() {
                Ok(path) => format!("{}: {}", tr("Selesai. Laporan"), path.display()),
                Err(error) => format!("{} {error}", tr("Selesai, tetapi")),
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
                    if self.status == tr("Memindai...") {
                        self.status = tr("Pemindaian selesai.").into();
                    }
                }
                Message::Listed(files) => {
                    self.busy = false;
                    self.status = format!("{} {}.", files.len(), tr("file ditampilkan"));
                    self.pages.files = files;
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
                self.status = tr("Hanya kategori Aman yang bisa dibersihkan dari sini.").into();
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
            self.ask(Action::Clean);
        }
    }

    pub fn key(&mut self, key: KeyEvent, sender: &Sender<Message>) {
        if self.splash().is_some() {
            self.born = None;
            return;
        }
        if let Some(who) = self.naming {
            let name = if who == 't' {
                &mut self.technician
            } else {
                &mut self.customer
            };
            match key.code {
                KeyCode::Enter | KeyCode::Esc => self.naming = None,
                KeyCode::Backspace => {
                    name.pop();
                }
                KeyCode::Char(c) if name.chars().count() < 40 => name.push(c),
                _ => {}
            }
            return;
        }
        if let Some((action, mut typed)) = self.confirm.take() {
            match key.code {
                KeyCode::Esc => return,
                KeyCode::Enter if typed == action.word() => return self.run_action(action, sender),
                KeyCode::Backspace => {
                    typed.pop();
                }
                KeyCode::Char(c) => typed.push(c.to_ascii_uppercase()),
                _ => {}
            }
            self.confirm = Some((action, typed));
            return;
        }
        if self.searching {
            match key.code {
                KeyCode::Enter => self.searching = false,
                KeyCode::Esc => {
                    self.searching = false;
                    self.query.clear();
                }
                KeyCode::Backspace => {
                    self.query.pop();
                }
                KeyCode::Char(c) => self.query.push(c),
                _ => {}
            }
            return;
        }
        match key.code {
            KeyCode::Esc if self.busy => {
                full::CANCEL.store(true, Ordering::Relaxed);
                return;
            }
            KeyCode::Char('q') | KeyCode::Esc if !self.busy => {
                self.quit = true;
                return;
            }
            KeyCode::Char('l') => return lang::toggle(),
            KeyCode::Char('m') => {
                self.still = !self.still;
                return;
            }
            KeyCode::Char(c @ ('t' | 'k')) if self.page == 2 => {
                self.naming = Some(c);
                return;
            }
            KeyCode::Char('/') => {
                self.searching = true;
                return;
            }
            KeyCode::Char(c @ '1'..='4') => {
                return self.open_page(c as usize - '1' as usize);
            }
            _ if self.page != 0 => return self.page_key(key.code, sender),
            _ => {}
        }
        let group = self.group.selected().unwrap_or(0);
        match key.code {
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
            MouseEventKind::ScrollUp => self.key(KeyCode::Up.into(), sender),
            MouseEventKind::ScrollDown => self.key(KeyCode::Down.into(), sender),
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(tab) = self.tab_areas.iter().position(|r| r.contains(at)) {
                    self.open_page(tab);
                } else if let Some(button) = self.buttons.iter().position(|r| r.contains(at)) {
                    let code = match (self.page, button) {
                        (0, 0) => KeyCode::Char('p'),
                        (0, _) => KeyCode::Char('b'),
                        (1, 0) | (2, 0) => KeyCode::Enter,
                        (2, _) => KeyCode::Char('r'),
                        (3, 0) => KeyCode::Char('p'),
                        _ => KeyCode::Char('h'),
                    };
                    self.key(code.into(), sender);
                } else if self.page != 0 {
                    if let Some(row) = at.y.checked_sub(self.table_area.y + 1) {
                        let row = usize::from(row) + self.pages.state.offset();
                        self.pages.state.select(Some(row));
                    }
                } else if self.group_area.contains(at) {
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
                }
            }
            _ => {}
        }
    }

    /// Lama pembuka berjalan, jika masih tampil.
    fn splash(&self) -> Option<Duration> {
        self.born
            .map(|b| b.elapsed())
            .filter(|t| *t < SPLASH && !self.still)
    }

    fn draw_splash(frame: &mut Frame, elapsed: Duration) {
        let area = frame.area();
        // Logo terbuka dari kiri ke kanan.
        let shown = (elapsed.as_millis() / 20) as usize;
        let lines: Vec<Line> = LOGO
            .iter()
            .map(|l| {
                let part: String = l.chars().take(shown).collect();
                let pad = l.chars().count().saturating_sub(shown);
                Line::from(format!("{part}{}", " ".repeat(pad))).centered()
            })
            .collect();
        let [_, middle, _] = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(5),
            Constraint::Fill(1),
        ])
        .areas(area);
        frame.render_widget(Paragraph::new(lines).style(Style::new().fg(PINK)), middle);
    }

    pub fn draw(&mut self, frame: &mut Frame) {
        let base = Style::new().bg(BACK).fg(Color::White);
        frame.render_widget(Block::new().style(base), frame.area());
        if let Some(elapsed) = self.splash() {
            return Self::draw_splash(frame, elapsed);
        }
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

        let spin = if self.busy && !self.still {
            SPINNER[self.tick % SPINNER.len()]
        } else {
            "◆"
        };
        let title = format!("{spin} MASSBIT v{}", env!("CARGO_PKG_VERSION"));
        let [brand, tabs] =
            Layout::horizontal([Constraint::Length(20), Constraint::Min(0)]).areas(top);
        frame.render_widget(Paragraph::new(title.fg(PINK).bold()), brand);
        let cells: [Rect; 4] = Layout::horizontal([Constraint::Length(15); 4]).areas(tabs);
        self.tab_areas = cells.map(|r| Rect { height: 1, ..r });
        for (i, name) in TABS.iter().enumerate() {
            let text = Paragraph::new(format!(" {} {} ", i + 1, tr(name)));
            let style = if i == self.page {
                Style::new().bg(PINK).fg(BACK)
            } else {
                Style::new().fg(PINK)
            };
            frame.render_widget(text.style(style), self.tab_areas[i]);
        }

        let panel = |name| {
            Block::bordered()
                .title(name)
                .border_style(Style::new().fg(PINK))
        };
        let highlight = Style::new().bg(PINK).fg(BACK);
        let groups = List::new(GROUPS.map(tr))
            .block(panel(tr("Kategori")))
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
                    Line::from(format!("{mark} {}", tr(&item.target.name))),
                    Line::from(human(item.total.bytes)).right_aligned(),
                    Line::from(bar.fg(PINK)),
                    Line::from(tr(item.target.level.label()).fg(color(item.target.level))),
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
            .header(Row::new([tr("Lokasi"), tr("Ukuran"), "", tr("Tingkat")]).bold())
            .block(panel(tr("Temuan")))
            .row_highlight_style(Style::new().bg(Color::Rgb(0x2A, 0x1B, 0x2B)));
        frame.render_stateful_widget(table, right, &mut self.table);

        let info = self
            .table
            .selected()
            .and_then(|row| visible.get(row))
            .map(|&i| {
                let item = &self.items[i];
                format!(
                    "{}\n{} {}, {} {}",
                    item.target.path.display(),
                    item.total.files,
                    tr("file"),
                    item.total.failed,
                    tr("tidak terbaca")
                )
            })
            .unwrap_or_default();
        let info = Paragraph::new(info)
            .block(panel(tr("Detail")))
            .wrap(Wrap { trim: true });
        frame.render_widget(info, detail);

        let [status, buttons] =
            Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(bottom);
        let text = format!(
            "{}: {}   {}",
            tr("Akan lega"),
            human(self.selected_bytes()),
            self.status
        );
        let mut text = text;
        if self.busy && !self.still {
            // Titik radar yang bergerak bolak-balik.
            let step = self.tick % 20;
            let at = step.min(20 - step);
            text.push_str(&format!("  {}●{}", "·".repeat(at), "·".repeat(10 - at)));
        }
        if self.page == 2 {
            text = format!(
                "{}: {}   {}: {}",
                tr("[T] Teknisi"),
                self.technician,
                tr("[K] Konsumen"),
                self.customer
            );
        }
        frame.render_widget(Paragraph::new(text), status);
        let labels = match self.page {
            0 => ["[P] Pindai", "[B] Bersihkan"],
            1 => ["[Enter] Pulihkan", "[H] Hapus"],
            2 => ["[Enter] Buka", "[R] Muat ulang"],
            _ => ["[P] File besar", "[H] Karantina"],
        };
        let [first, _, second, help] = Layout::horizontal([
            Constraint::Length(20),
            Constraint::Length(1),
            Constraint::Length(18),
            Constraint::Min(0),
        ])
        .areas(buttons);
        self.buttons = [first, second];
        for (label, area) in labels.into_iter().zip(self.buttons) {
            frame.render_widget(
                Paragraph::new(format!(" {}", tr(label))).style(highlight),
                area,
            );
        }
        let hint = format!(
            "  / {}: {}  [L] ID/EN  [Q] {}",
            tr("cari"),
            self.query,
            tr("Keluar")
        );
        frame.render_widget(Paragraph::new(hint.dim()), help);
        if self.page != 0 {
            self.table_area = middle.union(detail);
            self.draw_page(frame, self.table_area);
        }

        if let Some((action, typed)) = &self.confirm {
            let area = frame.area();
            let width = area.width.min(54);
            let height = area.height.min(8);
            let popup = Rect::new(
                area.x + (area.width - width) / 2,
                area.y + (area.height - height) / 2,
                width,
                height,
            );
            let what = match action {
                Action::Clean => format!(
                    "{} {}\n{}",
                    human(self.selected_bytes()),
                    tr("akan dihapus PERMANEN."),
                    tr("Tutup browser dulu.")
                ),
                Action::Purge(path) => {
                    format!("{}:\n{}", tr("Hapus PERMANEN sesi"), path.display())
                }
                Action::Quarantine(path) => {
                    format!("{}:\n{}", tr("Pindahkan ke karantina"), path.display())
                }
            };
            let text = format!(
                "{what}\n\n{} {} {}: {typed}",
                tr("Ketik"),
                action.word(),
                tr("lalu Enter (Esc batal)")
            );
            frame.render_widget(Clear, popup);
            frame.render_widget(
                Paragraph::new(text)
                    .style(base)
                    .block(panel(tr("Konfirmasi")))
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
