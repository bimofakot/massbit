//! Tab Karantina, Laporan, serta file besar dan ganda.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::Sender;
use std::thread;

use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Block, List, ListState};
use ratatui::Frame;

use super::{Action, App, Message, BACK, PINK};
use crate::lang::tr;
use crate::{clean, full, report, scan};

pub struct Entry {
    pub label: String,
    pub path: PathBuf,
}

#[derive(Default)]
pub struct Pages {
    pub saved: Vec<Entry>,
    pub files: Vec<Entry>,
    pub state: ListState,
}

fn drives() -> [PathBuf; 2] {
    [PathBuf::from("C:\\"), PathBuf::from("D:\\")]
}

fn entry(text: String, path: PathBuf) -> Entry {
    Entry {
        label: format!("{text}{}", path.display()),
        path,
    }
}

fn children(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

fn find_files(duplicates: bool) -> Vec<Entry> {
    let mut walk = full::Walk::default();
    for drive in drives().iter().filter(|d| d.exists()) {
        full::walk(drive, &mut walk);
    }
    let item = |prefix: &str, size: u64, path: &Path| {
        let level = tr(full::level_of(path).label());
        let text = format!("{prefix}{:>9} [{level}] ", scan::human(size));
        entry(text, path.to_path_buf())
    };
    if duplicates {
        full::duplicates(&walk.files)
            .into_iter()
            .take(100)
            .enumerate()
            .flat_map(|(n, (size, group))| {
                let prefix = format!("#{} ", n + 1);
                group
                    .iter()
                    .map(|p| item(&prefix, size, p))
                    .collect::<Vec<_>>()
            })
            .collect()
    } else {
        full::biggest(&walk.files, 100)
            .into_iter()
            .map(|(size, path)| item("", *size, path))
            .collect()
    }
}

impl App {
    /// Baris yang tampil sesuai tab dan kata pencarian.
    fn listed(&self) -> Vec<&Entry> {
        let all = if self.page == 3 {
            &self.pages.files
        } else {
            &self.pages.saved
        };
        let query = self.query.to_lowercase();
        all.iter()
            .filter(|e| e.label.to_lowercase().contains(&query))
            .collect()
    }

    pub(super) fn open_page(&mut self, page: usize) {
        self.page = page;
        self.query.clear();
        self.pages.state = ListState::default().with_selected(Some(0));
        self.pages.saved = match page {
            1 => drives()
                .iter()
                .flat_map(|d| children(&d.join(clean::FOLDER)))
                .map(|p| entry(String::new(), p))
                .collect(),
            2 => report::folders()
                .iter()
                .flat_map(|d| children(d))
                .map(|p| entry(String::new(), p))
                .collect(),
            _ => Vec::new(),
        };
    }

    pub(super) fn page_key(&mut self, code: KeyCode, sender: &Sender<Message>) {
        let row = self.pages.state.selected().unwrap_or(0);
        let last = self.listed().len().saturating_sub(1);
        let path = self.listed().get(row).map(|e| e.path.clone());
        match (self.page, code) {
            (_, KeyCode::Up) => self.pages.state.select(Some(row.saturating_sub(1))),
            (_, KeyCode::Down) => self.pages.state.select(Some((row + 1).min(last))),
            (1, KeyCode::Enter) => {
                if let Some(path) = path {
                    self.status = match clean::restore(&path) {
                        Ok(o) => format!(
                            "{} {}, {} {}.",
                            tr("Dipulihkan"),
                            o.files,
                            tr("dilewati"),
                            o.skipped
                        ),
                        Err(error) => format!("{}: {error}", tr("Gagal")),
                    };
                }
            }
            (1, KeyCode::Char('h')) => {
                if let Some(path) = path {
                    self.ask(Action::Purge(path));
                }
            }
            (2, KeyCode::Enter) => {
                if let Some(path) = path {
                    if Command::new("explorer").arg(path).spawn().is_err() {
                        self.status = tr("Laporan tidak bisa dibuka.").into();
                    }
                }
            }
            (2, KeyCode::Char('r')) => self.open_page(2),
            (3, KeyCode::Char(c @ ('p' | 'g'))) if !self.busy => {
                self.begin(tr("Memindai seluruh drive... (Esc batal)"));
                let sender = sender.clone();
                thread::spawn(move || {
                    let _ = sender.send(Message::Listed(find_files(c == 'g')));
                });
            }
            (3, KeyCode::Char('h')) if !self.busy => {
                if let Some(path) = path {
                    match clean::check(&path) {
                        Ok(path) => self.ask(Action::Quarantine(path)),
                        Err(error) => self.status = format!("{}: {error}", tr("Ditolak")),
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn draw_page(&mut self, frame: &mut Frame, area: Rect) {
        let rows: Vec<String> = self.listed().iter().map(|e| e.label.clone()).collect();
        let title = match self.page {
            1 => tr("Sesi karantina"),
            2 => tr("Laporan tersimpan"),
            _ => tr("File besar dan ganda (P: besar, G: ganda)"),
        };
        let list = List::new(rows)
            .block(
                Block::bordered()
                    .title(title)
                    .border_style(Style::new().fg(PINK)),
            )
            .highlight_style(Style::new().bg(PINK).fg(BACK).bold());
        frame.render_stateful_widget(list, area, &mut self.pages.state);
    }
}
