//! Halaman "Balikin file": isi karantina, pulihkan atau hapus permanen.

use std::fs;
use std::path::PathBuf;

use eframe::egui::{self, RichText};

use crate::clean;
use crate::full;
use crate::lang::t;
use crate::scan::human;

pub struct Session {
    pub path: PathBuf,
    files: usize,
    bytes: u64,
}

pub enum Action {
    Restore(PathBuf),
    Purge(PathBuf),
}

pub fn sessions() -> Vec<Session> {
    let mut list: Vec<Session> = ["C:\\", "D:\\"]
        .iter()
        .filter_map(|d| fs::read_dir(PathBuf::from(d).join(clean::FOLDER)).ok())
        .flat_map(|entries| entries.flatten())
        .map(|entry| {
            let mut walk = full::Walk::default();
            full::walk(&entry.path(), &mut walk);
            walk.files
                .retain(|(_, p)| !p.ends_with("manifest.tsv") && !p.ends_with("BACA-SAYA.txt"));
            Session {
                path: entry.path(),
                files: walk.files.len(),
                bytes: walk.files.iter().map(|f| f.0).sum(),
            }
        })
        .collect();
    list.sort_by(|a, b| b.path.file_name().cmp(&a.path.file_name()));
    list
}

/// Menggambar daftar. `asking` berisi sesi yang menunggu konfirmasi hapus.
pub fn show(ui: &mut egui::Ui, list: &[Session], asking: &mut Option<PathBuf>) -> Option<Action> {
    let mut action = None;
    if list.is_empty() {
        ui.weak(t(
            "Belum ada file yang dikarantina.",
            "Nothing in quarantine yet.",
        ));
    }
    for session in list {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let name = session
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            ui.label(RichText::new(name).strong())
                .on_hover_text(session.path.display().to_string());
            ui.weak(format!(
                "{} file(s), {}",
                session.files,
                human(session.bytes)
            ));
            ui.horizontal(|ui| {
                if asking.as_ref() == Some(&session.path) {
                    ui.label(t(
                        "Yakin? Nggak bisa dibalikin lagi.",
                        "Sure? This cannot be undone.",
                    ));
                    if ui.button(t("Yakin, hapus", "Yes, delete")).clicked() {
                        action = Some(Action::Purge(session.path.clone()));
                        *asking = None;
                    }
                    if ui.button(t("Nggak jadi", "Never mind")).clicked() {
                        *asking = None;
                    }
                } else {
                    if ui.button(t("Balikin", "Restore")).clicked() {
                        action = Some(Action::Restore(session.path.clone()));
                    }
                    if ui.button(t("Hapus permanen", "Delete forever")).clicked() {
                        *asking = Some(session.path.clone());
                    }
                }
            });
        });
    }
    action
}
