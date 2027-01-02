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
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let id = ui.make_persistent_id(title);
            CollapsingState::load_with_default_open(ui.ctx(), id, false)
                .show_header(ui, |ui| {
                    let mut all = usable > 0 && picked == usable;
                    let check = egui::Checkbox::new(&mut all, RichText::new(title).strong())
                        .indeterminate(picked > 0 && picked < usable);
                    if ui.add_enabled(usable > 0, check).changed() {
                        for item in &mut self.items {
                            if group_of(&item.target.name) == index {
                                item.checked = all && item.target.level == Level::Aman;
                            }
                        }
                    }
                    ui.weak(note);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(human(total));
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
        });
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

        egui::Frame::new().inner_margin(20).show(ui, |ui| {
            ui.label(RichText::new("◆ Massbit").color(PINK).strong());
            ui.add_space(8.0);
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
            let height = (ui.available_height() - 50.0).max(0.0);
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
                    let go = egui::Button::new(RichText::new("Gas bersihin").color(Color32::BLACK))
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
            .with_inner_size([820.0, 600.0])
            .with_min_inner_size([520.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Massbit",
        options,
        Box::new(|creation| {
            creation.egui_ctx.set_theme(egui::Theme::Dark);
            let mut window = Window::default();
            window.scan(&creation.egui_ctx);
            Ok(Box::new(window))
        }),
    )
}
