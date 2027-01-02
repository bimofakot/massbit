//! Jendela baru (masih uji coba): komponen egui asli, tanpa meniru terminal.

use std::env;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use eframe::egui::{self, collapsing_header::CollapsingState, Color32, RichText};

use crate::clean;
use crate::report::{self, Report};
use crate::scan::{self, human, Level, Target};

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
}

enum Message {
    Found(Target, u64),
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
                    let _ = sender.send(Message::Found(target, bytes));
                    ctx.request_repaint();
                }
            }
            let _ = sender.send(Message::Scanned);
            ctx.request_repaint();
        });
    }

    fn clean(&mut self, ctx: &egui::Context) {
        let targets: Vec<Target> = self
            .items
            .iter()
            .filter(|i| i.checked)
            .map(|i| i.target.clone())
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
                .map(|t| {
                    let out = clean::delete_safe(t, t.name.starts_with("File sementara"));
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
                Message::Found(target, bytes) => self.items.push(Item {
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
                    let mixed = picked > 0 && picked < usable;
                    let changed = ui
                        .add_enabled_ui(usable > 0, |ui| switch(ui, &mut all, mixed))
                        .inner
                        .changed();
                    if changed {
                        for item in &mut self.items {
                            if group_of(&item.target.name) == index {
                                item.checked = all && item.target.level == Level::Aman;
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
                        if group_of(&item.target.name) != index {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            let safe = item.target.level == Level::Aman;
                            let check = egui::Checkbox::new(&mut item.checked, &item.target.name);
                            ui.add_enabled(safe, check)
                                .on_hover_text(item.target.path.display().to_string());
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| ui.label(human(item.bytes)),
                            );
                        });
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
        let picked: u64 = self
            .items
            .iter()
            .filter(|i| i.checked)
            .map(|i| i.bytes)
            .sum();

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
