//! Halaman "Riwayat": laporan yang pernah disimpan.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use eframe::egui;

use crate::lang::t;
use crate::report;

/// Laporan terbaru di atas.
pub fn list() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = report::folders()
        .iter()
        .filter_map(|d| fs::read_dir(d).ok())
        .flat_map(|entries| entries.flatten().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "html"))
        .collect();
    files.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    files
}

pub fn show(ui: &mut egui::Ui, files: &[PathBuf]) {
    if files.is_empty() {
        ui.weak(t("Belum ada laporan.", "No reports yet."));
    }
    for path in files {
        ui.horizontal(|ui| {
            // Explorer membuka file HTML dengan browser bawaan.
            if ui.button(t("Buka", "Open")).clicked() {
                let _ = Command::new("explorer").arg(path).spawn();
            }
            ui.label(path.file_name().unwrap_or_default().to_string_lossy())
                .on_hover_text(path.display().to_string());
        });
    }
}
