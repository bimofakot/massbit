//! Recycle Bin: daftar dan hapusnya lewat Windows, sama seperti Recycle Bin asli.

use std::path::Path;

use eframe::egui;
use trash::os_limited::{list, metadata, purge_all};
use trash::{TrashItem, TrashItemSize};

use crate::full;
use crate::lang::tf;
use crate::scan::human;

/// Batas baris yang digambar agar tetap ringan.
const SHOWN: usize = 500;

pub struct Entry {
    item: TrashItem,
    bytes: u64,
    pub checked: bool,
}

/// Semua isi Recycle Bin dari semua drive, yang terbaru di atas.
pub fn load() -> Result<Vec<Entry>, trash::Error> {
    let mut items = list()?;
    items.sort_by_key(|i| std::cmp::Reverse(i.time_deleted));
    Ok(items
        .into_iter()
        .map(|item| {
            let bytes = match metadata(&item).map(|m| m.size) {
                Ok(TrashItemSize::Bytes(bytes)) => bytes,
                // Folder: Windows hanya memberi jumlah isi, jadi ukurannya dihitung.
                Ok(TrashItemSize::Entries(_)) => {
                    let mut walk = full::Walk::default();
                    full::walk(Path::new(&item.id), &mut walk);
                    walk.files.iter().map(|f| f.0).sum()
                }
                Err(_) => 0,
            };
            Entry {
                item,
                bytes,
                checked: false,
            }
        })
        .collect())
}

pub fn picked(entries: &[Entry]) -> u64 {
    entries.iter().filter(|e| e.checked).map(|e| e.bytes).sum()
}

pub fn total(entries: &[Entry]) -> u64 {
    entries.iter().map(|e| e.bytes).sum()
}

pub fn selected(entries: &[Entry]) -> Vec<TrashItem> {
    entries
        .iter()
        .filter(|e| e.checked)
        .map(|e| e.item.clone())
        .collect()
}

/// Hapus permanen lewat Windows.
pub fn purge(items: Vec<TrashItem>) -> Result<(), trash::Error> {
    purge_all(items)
}

pub fn rows(ui: &mut egui::Ui, entries: &mut [Entry]) {
    for entry in entries.iter_mut().take(SHOWN) {
        ui.horizontal(|ui| {
            let from = entry.item.original_parent.display().to_string();
            ui.checkbox(&mut entry.checked, entry.item.name.to_string_lossy())
                .on_hover_text(tf!("Asalnya dari {}", "Originally in {}", from));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.weak(human(entry.bytes))
            });
        });
    }
    if entries.len() > SHOWN {
        ui.weak(tf!(
            "Dan {} lainnya, ikut sakelar di atas.",
            "And {} more, following the switch above.",
            entries.len() - SHOWN
        ));
    }
}
