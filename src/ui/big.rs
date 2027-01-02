//! Halaman "File gede": file terbesar di drive C dan D. Yang dipilih dikarantina.

use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText};

use crate::clean;
use crate::full;
use crate::lang::{t, tf};
use crate::report;
use crate::scan::{human, Level};

const LIMIT: usize = 100;

pub struct Entry {
    bytes: u64,
    path: PathBuf,
    pub checked: bool,
}

pub fn scan() -> Vec<Entry> {
    let mut walk = full::Walk::default();
    for drive in ["C:\\", "D:\\"] {
        let drive = Path::new(drive);
        if drive.exists() {
            full::walk(drive, &mut walk);
        }
    }
    full::biggest(&walk.files, LIMIT)
        .into_iter()
        .map(|(bytes, path)| Entry {
            bytes: *bytes,
            path: path.clone(),
            checked: false,
        })
        .collect()
}

/// Karantina per drive, supaya file tidak disalin antar drive.
pub fn quarantine(paths: Vec<PathBuf>) -> String {
    let stamp = report::now().1;
    let (mut moved, mut skipped) = (0, 0);
    for path in paths {
        let session = clean::drive_root(&path).join(clean::FOLDER).join(&stamp);
        match clean::quarantine_many(&[path], &session) {
            Ok(out) => {
                moved += out.files;
                skipped += out.skipped;
            }
            Err(_) => skipped += 1,
        }
    }
    tf!(
        "{} file masuk Balikin file, {} dilewati.",
        "{} files moved to Restore, {} skipped.",
        moved,
        skipped
    )
}

pub fn picked(list: &[Entry]) -> Vec<PathBuf> {
    list.iter()
        .filter(|e| e.checked)
        .map(|e| e.path.clone())
        .collect()
}

pub fn show(ui: &mut egui::Ui, list: &mut [Entry]) {
    for entry in list {
        let locked = full::level_of(&entry.path) == Level::Terkunci;
        ui.horizontal(|ui| {
            let name = entry.path.file_name().unwrap_or_default().to_string_lossy();
            ui.add_enabled(
                !locked,
                egui::Checkbox::new(&mut entry.checked, name.as_ref()),
            )
            .on_disabled_hover_text(t("File sistem, dikunci.", "System file, locked."));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(human(entry.bytes));
            });
        });
        ui.label(
            RichText::new(entry.path.display().to_string())
                .small()
                .weak(),
        );
    }
}
