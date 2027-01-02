//! Jendela baru (masih uji coba): komponen egui asli, tanpa meniru terminal.

use std::collections::HashSet;
use std::env;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use eframe::egui::{self, collapsing_header::CollapsingState, Color32, RichText};

use crate::clean;
use crate::full;
use crate::report::{self, Report};
use crate::scan::{self, human, Level, Target};

/// Jumlah file terbesar yang ditampilkan per lokasi.
const SHOWN: usize = 100;
const PINK: Color32 = Color32::from_rgb(0xFF, 0x4F, 0xA3);
const GROUPS: [(&str, &str); 4] = [
    ("Sampah browser", "Tenang, akun tetap login"),
    ("Sisa-sisa Windows", "File sementara dan bekas update"),
    ("Recycle Bin", "Belum bisa dibersihkan dari sini"),
    ("Sampah ngoding", "Belum bisa dibersihkan dari sini"),
];

const CARD: Color32 = Color32::from_rgb(0x1A, 0x1D, 0x26);
const BACK: Color32 = Color32::from_rgb(0x0F, 0x11, 0x17);
const SIDE: Color32 = Color32::from_rgb(0x14, 0x16, 0x1E);

/// Sakelar geser; `mixed` berarti hanya sebagian isi yang dipilih.
fn switch(ui: &mut egui::Ui, on: &mut bool, mixed: bool) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(egui::vec2(38.0, 20.0), egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let enabled = ui.is_enabled();
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, enabled, *on, "Pilih semua")
    });
    let t = ui.ctx().animate_value_with_time(
        response.id,
        if mixed { 0.5 } else { f32::from(u8::from(*on)) },
        0.12,
    );
    let fill = if t > 0.0 {
        PINK
    } else {
        Color32::from_gray(70)
    };
    ui.painter().rect_filled(rect, 10.0, fill);
    let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
    ui.painter()
        .circle_filled(egui::pos2(x, rect.center().y), 7.0, Color32::WHITE);
    response
}

fn badge(ui: &mut egui::Ui, safe: bool) {
    let (text, color) = if safe {
        ("Aman", Color32::from_rgb(0x3D, 0xDC, 0x97))
    } else {
        ("Segera hadir", Color32::from_rgb(0xFF, 0xC8, 0x57))
    };
    ui.label(
        RichText::new(text)
            .small()
            .color(color)
            .background_color(color.gamma_multiply(0.15)),
    );
}

fn sidebar(ui: &mut egui::Ui) {
    ui.label(RichText::new("◆ Massbit").color(PINK).size(20.0).strong());
    ui.add_space(20.0);
    let _ = ui.selectable_label(true, RichText::new("Bersih-bersih").size(15.0));
    ui.add_space(6.0);
    for name in ["File gede", "Balikin file", "Riwayat"] {
        ui.add_enabled(false, egui::Label::new(name))
            .on_disabled_hover_text("Segera hadir. Untuk sekarang, buka Massbit tanpa --baru.");
        ui.add_space(6.0);
    }
}

fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(14.0, 7.0);
        style.visuals.panel_fill = BACK;
        style.visuals.selection.bg_fill = PINK.gamma_multiply(0.35);
        style.visuals.selection.stroke.color = Color32::WHITE;
        for widget in [
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
        ] {
            widget.corner_radius = 8.into();
        }
    });
}

struct Item {
    target: Target,
    bytes: u64,
    checked: bool,
    /// Semua file di lokasi ini, dari yang terbesar.
    files: Vec<(u64, PathBuf)>,
    /// File yang tidak ingin dihapus.
    keep: HashSet<PathBuf>,
}

impl Item {
    fn picked(&self) -> u64 {
        if !self.checked {
            return 0;
        }
        let kept: u64 = self
            .files
            .iter()
            .filter(|(_, path)| self.keep.contains(path))
            .map(|(size, _)| size)
            .sum();
        self.bytes.saturating_sub(kept)
    }

    fn choose(&mut self, on: bool) {
        self.checked = on && self.target.level == Level::Aman;
        self.keep.clear();
    }

    fn row(&mut self, ui: &mut egui::Ui) {
        let safe = self.target.level == Level::Aman;
        let id = ui
            .make_persistent_id(&self.target.path)
            .with(&self.target.name);
        CollapsingState::load_with_default_open(ui.ctx(), id, false)
            .show_header(ui, |ui| {
                let mut on = self.checked;
                let check = egui::Checkbox::new(&mut on, &self.target.name)
                    .indeterminate(self.checked && !self.keep.is_empty());
                if ui
                    .add_enabled(safe, check)
                    .on_hover_text(self.target.path.display().to_string())
                    .changed()
                {
                    self.choose(on);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(human(self.bytes))
                });
            })
            .body(|ui| self.file_list(ui, safe));
    }

    fn file_list(&mut self, ui: &mut egui::Ui, safe: bool) {
        if self.files.is_empty() {
            ui.weak("Kosong, atau tidak bisa dibaca.");
            return;
        }
        let mut changed = None;
        for (size, path) in self.files.iter().take(SHOWN) {
            let mut on = self.checked && !self.keep.contains(path);
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(safe, egui::Checkbox::new(&mut on, name.as_ref()))
                    .on_hover_text(path.display().to_string())
                    .changed()
                {
                    changed = Some((path.clone(), on));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(human(*size))
                });
            });
        }
        if self.files.len() > SHOWN {
            ui.weak(format!(
                "Dan {} file kecil lainnya, ikut pilihan lokasi ini.",
                self.files.len() - SHOWN
            ));
        }
        if let Some((path, on)) = changed {
            if !on {
                self.keep.insert(path);
            } else {
                // Lokasi belum dipilih: hanya file ini yang ikut dihapus.
                if !self.checked {
                    self.checked = true;
                    self.keep = self.files.iter().map(|(_, p)| p.clone()).collect();
                }
                self.keep.remove(&path);
            }
            if self.files.iter().all(|(_, p)| self.keep.contains(p)) {
                self.choose(false);
            }
        }
    }
}

/// Daftar file di sebuah lokasi, mengikuti aturan awalan nama yang sama dengan pembersih.
fn list_files(target: &Target) -> Vec<(u64, PathBuf)> {
    let mut walk = full::Walk::default();
    if target.level == Level::Aman {
        full::walk(&target.path, &mut walk);
    }
    if let Some(prefix) = target.prefix {
        walk.files.retain(|(_, path)| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            path.parent() == Some(target.path.as_path()) && name.starts_with(prefix)
        });
    }
    walk.files.sort_by_key(|f| std::cmp::Reverse(f.0));
    walk.files
}

enum Message {
    Found(Target, u64, Vec<(u64, PathBuf)>),
    Scanned,
    Cleaned(String),
}

#[derive(Default)]
struct Window {
    items: Vec<Item>,
    receiver: Option<Receiver<Message>>,
    confirm: bool,
    status: String,
}

fn group_of(name: &str) -> usize {
    if name.starts_with("Chrome") || name.starts_with("Edge") || name.contains("Firefox") {
        0
    } else if name.starts_with("Recycle") {
        2
    } else if name.starts_with("File sementara")
        || name.contains("Windows")
        || name.contains("gambar")
    {
        1
    } else {
        3
    }
}

impl Window {
    fn scan(&mut self, ctx: &egui::Context) {
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.items.clear();
        let ctx = ctx.clone();
        thread::spawn(move || {
            if let (Some(local), Some(windows)) =
                (env::var_os("LOCALAPPDATA"), env::var_os("SystemRoot"))
            {
                let local = PathBuf::from(local);
                let drives = [PathBuf::from("C:\\"), PathBuf::from("D:\\")];
                let mut targets = scan::known_targets(&local, &PathBuf::from(windows), &drives);
                if let Some(home) = env::var_os("USERPROFILE") {
                    targets.extend(scan::dev_targets(&local, &PathBuf::from(home)));
                }
                for target in targets {
                    let bytes = scan::measure(&target).bytes;
                    let files = list_files(&target);
                    let _ = sender.send(Message::Found(target, bytes, files));
                    ctx.request_repaint();
                }
            }
            let _ = sender.send(Message::Scanned);
            ctx.request_repaint();
        });
    }

    fn clean(&mut self, ctx: &egui::Context) {
        let targets: Vec<(Target, HashSet<PathBuf>)> = self
            .items
            .iter()
            .filter(|i| i.checked)
            .map(|i| (i.target.clone(), i.keep.clone()))
            .collect();
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.status = "Lagi bersih-bersih...".into();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let free_before = report::free_space();
            let mut freed = 0;
            let rows = targets
                .iter()
                .map(|(t, keep)| {
                    let out =
                        clean::delete_safe_except(t, t.name.starts_with("File sementara"), keep);
                    freed += out.bytes;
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
                Ok(_) => format!("Beres! Lega {}. Laporan sudah disimpan.", human(freed)),
                Err(error) => format!("Lega {}, tapi laporan gagal: {error}", human(freed)),
            };
            let _ = sender.send(Message::Cleaned(text));
            ctx.request_repaint();
        });
    }

    fn receive(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.receiver.take() else {
            return;
        };
        while let Ok(message) = receiver.try_recv() {
            match message {
                Message::Found(target, bytes, files) => self.items.push(Item {
                    files,
                    keep: HashSet::new(),
                    checked: target.level == Level::Aman,
                    target,
                    bytes,
                }),
                Message::Scanned => return,
                Message::Cleaned(text) => {
                    self.status = text;
                    return self.scan(ctx);
                }
            }
        }
        self.receiver = Some(receiver);
    }

    fn group(&mut self, ui: &mut egui::Ui, index: usize) {
        let (title, note) = GROUPS[index];
        let mine = || {
            self.items
                .iter()
                .filter(|i| group_of(&i.target.name) == index)
        };
        let total: u64 = mine().map(|i| i.bytes).sum();
        let usable = mine().filter(|i| i.target.level == Level::Aman).count();
        let picked = mine().filter(|i| i.checked).count();
        if mine().count() == 0 {
            return;
        }
        let all_bytes: u64 = self.items.iter().map(|i| i.bytes).sum();
        let share = total as f32 / all_bytes.max(1) as f32;
        let card = egui::Frame::new()
            .fill(CARD)
            .corner_radius(12)
            .inner_margin(14);
        card.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let id = ui.make_persistent_id(title);
            CollapsingState::load_with_default_open(ui.ctx(), id, false)
                .show_header(ui, |ui| {
                    let mut all = picked > 0;
                    let mixed = picked > 0
                        && (picked < usable
                            || self
                                .items
                                .iter()
                                .any(|i| group_of(&i.target.name) == index && !i.keep.is_empty()));
                    let changed = ui
                        .add_enabled_ui(usable > 0, |ui| switch(ui, &mut all, mixed))
                        .inner
                        .changed();
                    if changed {
                        for item in &mut self.items {
                            if group_of(&item.target.name) == index {
                                item.choose(all);
                            }
                        }
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(title).size(15.0).strong());
                            badge(ui, usable > 0);
                        });
                        ui.weak(note);
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(human(total)).size(16.0));
                    });
                })
                .body(|ui| {
                    for item in &mut self.items {
                        if group_of(&item.target.name) == index {
                            item.row(ui);
                        }
                    }
                });
            ui.add(egui::ProgressBar::new(share).desired_height(4.0).fill(PINK));
        });
        ui.add_space(2.0);
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.receive(&ctx);
        let busy = self.receiver.is_some();
        // Jangan menutup di tengah proses.
        if busy && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let picked: u64 = self.items.iter().map(Item::picked).sum();

        egui::Panel::left("menu")
            .resizable(false)
            .exact_size(150.0)
            .frame(egui::Frame::new().fill(SIDE).inner_margin(14))
            .show_inside(ui, sidebar);
        let page = egui::Frame::new().fill(BACK).inner_margin(20);
        egui::CentralPanel::default()
            .frame(page)
            .show_inside(ui, |ui| {
                ui.weak("Bisa lega sampai");
                ui.horizontal(|ui| {
                    ui.label(RichText::new(human(picked)).size(32.0).strong());
                    if busy {
                        ui.spinner();
                    } else if ui.button("Cek lagi").clicked() {
                        self.status.clear();
                        self.scan(&ctx);
                    }
                });
                ui.label(&self.status);
                let height = (ui.available_height() - 52.0).max(0.0);
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.add_enabled_ui(!busy && !self.confirm, |ui| {
                            for index in 0..GROUPS.len() {
                                self.group(ui, index);
                            }
                        });
                    });
                ui.horizontal(|ui| {
                    let size = egui::vec2(160.0, 36.0);
                    if self.confirm {
                        ui.label("Yakin? File ini dihapus permanen.");
                        let yes = egui::Button::new("Yakin, sikat").fill(PINK).min_size(size);
                        if ui.add(yes).clicked() {
                            self.confirm = false;
                            self.clean(&ctx);
                        }
                        if ui.button("Nggak jadi").clicked() {
                            self.confirm = false;
                        }
                    } else {
                        let go =
                            egui::Button::new(RichText::new("Gas bersihin").color(Color32::BLACK))
                                .fill(PINK)
                                .min_size(size);
                        if ui.add_enabled(!busy && picked > 0, go).clicked() {
                            self.confirm = true;
                        }
                    }
                });
            });
    }
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Massbit")
            .with_inner_size([880.0, 620.0])
            .with_min_inner_size([640.0, 440.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Massbit",
        options,
        Box::new(|creation| {
            style(&creation.egui_ctx);
            let mut window = Window::default();
            window.scan(&creation.egui_ctx);
            Ok(Box::new(window))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_yang_disimpan_tidak_dihitung() {
        let mut item = Item {
            target: Target {
                level: Level::Aman,
                name: "uji".into(),
                path: PathBuf::from("uji"),
                prefix: None,
            },
            bytes: 30,
            checked: true,
            files: vec![(20, "uji/a".into()), (10, "uji/b".into())],
            keep: HashSet::new(),
        };
        item.keep.insert("uji/a".into());
        assert_eq!(item.picked(), 10);
        item.choose(false);
        assert_eq!(item.picked(), 0);
    }

    #[test]
    fn file_yang_disimpan_tidak_dihapus() {
        let dir = env::temp_dir().join(format!("massbit-uji-simpan-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (kept, gone) = (dir.join("simpan.txt"), dir.join("hapus.txt"));
        std::fs::write(&kept, "a").unwrap();
        std::fs::write(&gone, "b").unwrap();
        let target = Target {
            level: Level::Aman,
            name: "uji".into(),
            path: dir.clone(),
            prefix: None,
        };
        let out = clean::delete_safe_except(&target, false, &HashSet::from([kept.clone()]));
        assert_eq!(out.files, 1);
        assert!(kept.exists() && !gone.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
