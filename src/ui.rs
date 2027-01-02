//! Jendela Massbit dengan komponen egui asli.

mod bin;
mod history;
mod restore;
mod update;

use std::collections::{HashMap, HashSet};
use std::env;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::SystemTime;

use eframe::egui::{self, Color32, RichText};

use crate::clean;
use crate::full;
use crate::lang::{self, t, tf};
use crate::report::{self, Report};
use crate::scan::{self, human, Level, Target};

/// Jumlah file terbesar yang ditampilkan per lokasi.
const SHOWN: usize = 100;
/// Tinggi satu baris tabel.
const ROW: f32 = 32.0;
const PINK: Color32 = Color32::from_rgb(0xFF, 0x4F, 0xA3);
/// (judul, title, catatan, note)
const GROUPS: [[&str; 4]; 4] = [
    [
        "Sampah browser",
        "Browser junk",
        "Tenang, akun tetap login",
        "You stay signed in",
    ],
    [
        "Sisa-sisa Windows",
        "Windows leftovers",
        "File sementara, log, dan bekas update",
        "Temporary files, logs, and update leftovers",
    ],
    [
        "Recycle Bin",
        "Recycle Bin",
        "Dihapus permanen, cek dulu",
        "Deleted forever, check first",
    ],
    [
        "Sampah ngoding",
        "Developer junk",
        "Dikarantina dulu, nanti bisa diunduh ulang",
        "Quarantined first, downloads again later",
    ],
];

const CARD: Color32 = Color32::from_rgb(0x1A, 0x1D, 0x26);
const BACK: Color32 = Color32::from_rgb(0x0F, 0x11, 0x17);
const SIDE: Color32 = Color32::from_rgb(0x14, 0x16, 0x1E);

/// Sakelar geser; `mixed` berarti hanya sebagian isi yang dipilih.
fn switch(ui: &mut egui::Ui, on: &mut bool, mixed: bool) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(egui::vec2(44.0, 24.0), egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let enabled = ui.is_enabled();
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            enabled,
            *on,
            t("Pilih semua", "Select all"),
        )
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
    ui.painter().rect_filled(rect, 12.0, fill);
    let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, t);
    ui.painter()
        .circle_filled(egui::pos2(x, rect.center().y), 9.0, Color32::WHITE);
    response
}

fn badge(ui: &mut egui::Ui, safe: bool) {
    let (text, color) = if safe {
        (t("Aman", "Safe"), Color32::from_rgb(0x3D, 0xDC, 0x97))
    } else {
        (
            t("Cek dulu", "Check first"),
            Color32::from_rgb(0xFF, 0xC8, 0x57),
        )
    };
    ui.label(
        RichText::new(text)
            .small()
            .color(color)
            .background_color(color.gamma_multiply(0.15)),
    );
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Page {
    #[default]
    Clean,
    Restore,
    History,
}

/// Lebar jendela dalam tiga golongan; dipakai untuk menata tampilan.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Screen {
    /// Kurang dari 900: menu ikon.
    Compact,
    /// 900 sampai 1399.
    Medium,
    /// 1400 ke atas.
    Wide,
}

impl Screen {
    fn of(width: f32) -> Self {
        if width < 900.0 {
            Screen::Compact
        } else if width < 1400.0 {
            Screen::Medium
        } else {
            Screen::Wide
        }
    }
}

fn sidebar(ui: &mut egui::Ui, page: &mut Page, screen: Screen) {
    let compact = screen == Screen::Compact;
    let logo = if compact { "◆" } else { "◆ Massbit" };
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
    ui.label(RichText::new(logo).color(PINK).size(24.0).strong());
    ui.add_space(20.0);
    for (target, icon, name) in [
        (Page::Clean, "✨", t("Bersih-bersih", "Clean up")),
        (Page::Restore, "↩", t("Balikin file", "Restore")),
        (Page::History, "🕘", t("Riwayat", "History")),
    ] {
        let response = if compact {
            ui.vertical_centered(|ui| {
                ui.selectable_label(*page == target, RichText::new(icon).size(24.0))
            })
            .inner
            .on_hover_text(name)
        } else {
            ui.selectable_label(*page == target, format!("{icon}  {name}"))
        };
        if response.clicked() {
            *page = target;
        }
        ui.add_space(6.0);
    }
}

fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        use egui::{FontFamily, FontId, TextStyle};
        style.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(24.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(16.0, FontFamily::Proportional)),
            (
                TextStyle::Button,
                FontId::new(16.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new(14.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(15.0, FontFamily::Monospace),
            ),
        ]
        .into();
        style.spacing.interact_size.y = 32.0;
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
    /// Waktu diubah tiap file, dibaca sekali saat barisnya tampil.
    times: HashMap<PathBuf, Option<SystemTime>>,
    /// Daftar file lokasi ini sedang dibuka di tabel.
    expanded: bool,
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
        self.checked = on && self.usable();
        self.keep.clear();
    }

    fn usable(&self) -> bool {
        matches!(self.target.level, Level::Aman | Level::HatiHati)
    }

    /// File yang dipilih.
    fn selected(&self) -> Vec<PathBuf> {
        self.files
            .iter()
            .map(|(_, p)| p)
            .filter(|p| !self.keep.contains(*p))
            .cloned()
            .collect()
    }

    fn modified(&mut self, path: &Path) -> Option<SystemTime> {
        *self
            .times
            .entry(path.to_path_buf())
            .or_insert_with(|| std::fs::metadata(path).and_then(|m| m.modified()).ok())
    }

    /// Centang atau lepas satu file.
    fn set_file(&mut self, path: PathBuf, on: bool) {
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

/// Seberapa lama file tidak diubah.
#[derive(Debug, PartialEq)]
enum Age {
    Today,
    Yesterday,
    Days(u64),
    Months(u64),
    Years(u64),
}

impl Age {
    fn of(days: u64) -> Self {
        match days {
            0 => Age::Today,
            1 => Age::Yesterday,
            2..=29 => Age::Days(days),
            30..=364 => Age::Months(days / 30),
            _ => Age::Years(days / 365),
        }
    }
}

fn age(time: Option<SystemTime>) -> String {
    let Some(time) = time else {
        return "-".into();
    };
    let days = SystemTime::now()
        .duration_since(time)
        .map_or(0, |d| d.as_secs() / 86_400);
    match Age::of(days) {
        Age::Today => t("Hari ini", "Today").to_string(),
        Age::Yesterday => t("Kemarin", "Yesterday").to_string(),
        Age::Days(n) => tf!("{} hari lalu", "{} days ago", n),
        Age::Months(n) => tf!("{} bulan lalu", "{} months ago", n),
        Age::Years(n) => tf!("{} tahun lalu", "{} years ago", n),
    }
}

/// Satu baris di tabel file.
enum Row {
    /// Judul lokasi (indeks item).
    Head(usize),
    /// Satu file (indeks item, indeks file).
    File(usize, usize),
    /// Jumlah file kecil yang tidak digambar.
    More(usize),
    /// Lokasi kosong atau tidak terbaca.
    Empty,
}

/// Lebar kolom tabel: Nama, Folder, Diubah, Ukuran. Folder 0 berarti disembunyikan.
fn columns(width: f32) -> [f32; 4] {
    let (modified, size, gap) = (120.0, 90.0, 8.0);
    let rest = width - modified - size - gap * 3.0;
    if rest < 260.0 {
        [
            (width - modified - size - gap * 2.0).max(80.0),
            0.0,
            modified,
            size,
        ]
    } else {
        [rest * 0.55, rest * 0.45, modified, size]
    }
}

/// Kolom berukuran tetap yang isinya tersusun ke bawah, apa pun tata letak induknya.
fn pane(ui: &mut egui::Ui, size: egui::Vec2, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_min_size(size);
        ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
        add(ui);
    });
}

/// Satu sel tabel dengan lebar tetap; teks yang panjang dipotong.
fn cell(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, ROW),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_size(egui::vec2(width, ROW));
            ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            add(ui);
        },
    );
}

/// Daftar file di sebuah lokasi, mengikuti aturan awalan nama yang sama dengan pembersih.
fn list_files(target: &Target) -> (u64, Vec<(u64, PathBuf)>) {
    let mut walk = full::Walk::default();
    if matches!(target.level, Level::Aman | Level::HatiHati) {
        full::walk(&target.path, &mut walk);
    }
    if let Some(prefix) = target.prefix {
        walk.files.retain(|(_, path)| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            path.parent() == Some(target.path.as_path()) && name.starts_with(prefix)
        });
    }
    let bytes = walk.files.iter().map(|f| f.0).sum();
    walk.files.retain(|(_, p)| !p.ends_with("desktop.ini"));
    walk.files.sort_by_key(|f| std::cmp::Reverse(f.0));
    (bytes, walk.files)
}

enum Message {
    Found(Target, u64, Vec<(u64, PathBuf)>),
    Bin(Result<Vec<bin::Entry>, String>),
    Scanned,
    Cleaned(String),
}

#[derive(Default)]
struct Window {
    items: Vec<Item>,
    receiver: Option<Receiver<Message>>,
    confirm: bool,
    status: String,
    page: Page,
    reports: Vec<PathBuf>,
    sessions: Vec<restore::Session>,
    asking: Option<PathBuf>,
    bin: Vec<bin::Entry>,
    technician: String,
    customer: String,
    full: bool,
    update_confirm: bool,
    /// Kategori yang sedang dilihat isinya (indeks GROUPS).
    open: Option<usize>,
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
        self.bin.clear();
        let full = self.full;
        let ctx = ctx.clone();
        thread::spawn(move || {
            if let (Some(local), Some(windows)) =
                (env::var_os("LOCALAPPDATA"), env::var_os("SystemRoot"))
            {
                let local = PathBuf::from(local);
                let drives = [PathBuf::from("C:\\"), PathBuf::from("D:\\")];
                let mut targets = scan::known_targets(&local, &PathBuf::from(&windows), &drives);
                if full {
                    if let Some(data) = env::var_os("ProgramData") {
                        targets.extend(scan::full_targets(
                            &local,
                            &PathBuf::from(&windows),
                            &PathBuf::from(data),
                        ));
                    }
                    if let Some(home) = env::var_os("USERPROFILE") {
                        targets.extend(scan::dev_targets(&local, &PathBuf::from(home)));
                    }
                }
                // Recycle Bin dibaca lewat Windows, bukan sebagai folder biasa.
                targets.retain(|t| !t.name.starts_with("Recycle"));
                for target in targets {
                    let (bytes, files) = list_files(&target);
                    let _ = sender.send(Message::Found(target, bytes, files));
                    ctx.request_repaint();
                }
            }
            let _ = sender.send(Message::Bin(bin::load().map_err(|e| e.to_string())));
            let _ = sender.send(Message::Scanned);
            ctx.request_repaint();
        });
    }

    fn clean(&mut self, ctx: &egui::Context) {
        let targets: Vec<(Target, HashSet<PathBuf>, Vec<PathBuf>)> = self
            .items
            .iter()
            .filter(|i| i.checked)
            .map(|i| (i.target.clone(), i.keep.clone(), i.selected()))
            .collect();
        let trashed = bin::selected(&self.bin);
        let trashed_bytes = bin::picked(&self.bin);
        let (technician, customer) = (self.technician.clone(), self.customer.clone());
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.status = t("Lagi bersih-bersih...", "Cleaning up...").into();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let free_before = report::free_space();
            let mut freed = 0;
            let stamp = report::now().1;
            let mut held = 0;
            let mut rows: Vec<_> = targets
                .iter()
                .map(|(t, keep, selected)| {
                    if t.level == Level::Aman {
                        let recent = t.name.starts_with("File sementara");
                        let out = clean::delete_safe_except(t, recent, keep);
                        freed += out.bytes;
                        return (t.name.clone(), out.files, out.bytes, out.skipped);
                    }
                    // Hati-hati: dipindah ke karantina di drive yang sama.
                    let session = clean::drive_root(&t.path).join(clean::FOLDER).join(&stamp);
                    let name = format!("{} (karantina)", t.name);
                    match clean::quarantine_many(selected, &session) {
                        Ok(out) => {
                            held += out.bytes;
                            (name, out.files, out.bytes, out.skipped)
                        }
                        Err(_) => (name, 0, 0, selected.len() as u64),
                    }
                })
                .collect();
            if !trashed.is_empty() {
                let count = trashed.len() as u64;
                let row = match bin::purge(trashed) {
                    Ok(()) => {
                        freed += trashed_bytes;
                        (count, trashed_bytes, 0)
                    }
                    Err(_) => (0, 0, count),
                };
                rows.push(("Recycle Bin".into(), row.0, row.1, row.2));
            }
            let report = Report {
                technician,
                customer,
                rows,
                free_before,
                free_after: report::free_space(),
            };
            let text = match report.save() {
                Ok(_) => tf!(
                    "Beres! Lega {}, {} masuk Balikin file. Laporan disimpan.",
                    "Done! Freed {}, {} moved to Restore. Report saved.",
                    human(freed),
                    human(held)
                ),
                Err(error) => tf!(
                    "Lega {}, tapi laporan gagal: {}",
                    "Freed {}, but the report failed: {}",
                    human(freed),
                    error
                ),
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
                    times: HashMap::new(),
                    expanded: false,
                    checked: false,
                    target,
                    bytes,
                }),
                Message::Bin(Ok(entries)) => self.bin = entries,
                Message::Bin(Err(error)) => {
                    self.status = tf!(
                        "Recycle Bin tidak bisa dibaca: {}",
                        "Cannot read Recycle Bin: {}",
                        error
                    );
                }
                Message::Scanned => return,
                Message::Cleaned(text) => {
                    self.status = text;
                    self.sessions = restore::sessions();
                    return self.scan(ctx);
                }
            }
        }
        self.receiver = Some(receiver);
    }

    /// Update lama dibersihkan oleh Windows sendiri, terpisah dari daftar.
    fn update_row(&mut self, ui: &mut egui::Ui, busy: bool) {
        let ctx = ui.ctx().clone();
        ui.add_enabled_ui(!busy && !self.confirm, |ui| {
            ui.horizontal_wrapped(|ui| {
                if !self.update_confirm {
                    let text = t("Bersihkan update lama", "Clean old updates");
                    self.update_confirm = ui.button(text).clicked();
                    return;
                }
                ui.label(t(
                    "Butuh Administrator dan bisa lama. Lanjut?",
                    "Needs Administrator and can be slow. Continue?",
                ));
                if ui.button(t("Lanjut", "Continue")).clicked() {
                    self.update_confirm = false;
                    self.background(&ctx, || Message::Cleaned(update::clean()));
                }
                if ui.button(t("Nggak jadi", "Never mind")).clicked() {
                    self.update_confirm = false;
                }
            });
        });
    }

    /// Menjalankan pekerjaan berat di luar jendela agar tetap halus.
    fn background(&mut self, ctx: &egui::Context, job: impl FnOnce() -> Message + Send + 'static) {
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.status = t("Sebentar...", "One sec...").into();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = sender.send(job());
            ctx.request_repaint();
        });
    }

    fn restore_view(&mut self, ui: &mut egui::Ui, busy: bool) {
        ui.label(
            RichText::new(t("Balikin file", "Restore"))
                .size(24.0)
                .strong(),
        );
        ui.weak(t(
            "Ruang baru benar-benar lega setelah dihapus permanen.",
            "Space is only freed after permanent delete.",
        ));
        if busy {
            ui.spinner();
        }
        ui.label(&self.status);
        let action = egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    restore::show(ui, &self.sessions, &mut self.asking)
                })
                .inner
            })
            .inner;
        if let Some(action) = action {
            self.run(action, ui.ctx());
        }
    }

    fn run(&mut self, action: restore::Action, ctx: &egui::Context) {
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.status = t("Sebentar...", "One sec...").into();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let text = match action {
                restore::Action::Restore(path) => match clean::restore(&path) {
                    Ok(out) => {
                        if out.skipped == 0 {
                            let _ = clean::purge(&path);
                        }
                        tf!(
                            "{} file balik, {} dilewati.",
                            "{} files restored, {} skipped.",
                            out.files,
                            out.skipped
                        )
                    }
                    Err(error) => tf!("Gagal balikin: {}", "Restore failed: {}", error),
                },
                restore::Action::Purge(path) => match clean::purge(&path) {
                    Ok(()) => t("Sudah dihapus permanen.", "Permanently deleted.").into(),
                    Err(error) => tf!("Gagal hapus: {}", "Delete failed: {}", error),
                },
            };
            let _ = sender.send(Message::Cleaned(text));
            ctx.request_repaint();
        });
    }

    /// Kategori yang punya isi; Recycle Bin selalu ada.
    fn visible(&self) -> Vec<usize> {
        (0..GROUPS.len())
            .filter(|&i| i == 2 || self.items.iter().any(|it| group_of(&it.target.name) == i))
            .collect()
    }

    /// Kartu kategori dan isinya: satu layar di jendela sempit, dua kolom di jendela lebar.
    fn body(&mut self, ui: &mut egui::Ui, compact: bool, height: f32, settle: bool) {
        if settle {
            let visible = self.visible();
            if !self.open.is_some_and(|o| visible.contains(&o)) {
                self.open = if compact {
                    None
                } else {
                    visible.first().copied()
                };
            }
        }
        if compact {
            let size = egui::vec2(ui.available_width(), height);
            return pane(ui, size, |ui| match self.open {
                Some(index) => self.detail(ui, index, true),
                None => self.scroll_cards(ui, true),
            });
        }
        let gap = ui.spacing().item_spacing.x;
        let left = (ui.available_width() * 0.4).clamp(300.0, 470.0);
        let right = (ui.available_width() - left - gap).max(0.0);
        ui.horizontal_top(|ui| {
            pane(ui, egui::vec2(left, height), |ui| {
                self.scroll_cards(ui, false)
            });
            pane(ui, egui::vec2(right, height), |ui| {
                if let Some(index) = self.open {
                    self.detail(ui, index, false);
                }
            });
        });
    }

    fn scroll_cards(&mut self, ui: &mut egui::Ui, compact: bool) {
        egui::ScrollArea::vertical()
            .id_salt("kategori")
            .auto_shrink(false)
            .show(ui, |ui| self.cards(ui, compact));
    }

    /// Kartu-kartu kategori dalam grid, 1 sampai 4 kolom sesuai lebar.
    fn cards(&mut self, ui: &mut egui::Ui, compact: bool) {
        let visible = self.visible();
        let gap = ui.spacing().item_spacing.x;
        let cols = (((ui.available_width() + gap) / (220.0 + gap)) as usize).clamp(1, 4);
        for chunk in visible.chunks(cols) {
            ui.columns(cols, |columns| {
                for (column, &index) in columns.iter_mut().zip(chunk) {
                    self.card(column, index, compact);
                }
            });
        }
    }

    fn card(&mut self, ui: &mut egui::Ui, index: usize, compact: bool) {
        let [title, title_en, note, note_en] = GROUPS[index];
        let (title, note) = (t(title, title_en), t(note, note_en));
        let bin_total = bin::total(&self.bin);
        let all_bytes = self.items.iter().map(|i| i.bytes).sum::<u64>() + bin_total;
        // (total, dipilih, bisa dipilih, sebagian, aman, catatan)
        let (total, picked, usable, mixed, safe, note) = if index == 2 {
            let checked = self.bin.iter().filter(|e| e.checked).count();
            let count = self.bin.len();
            let mixed = checked > 0 && checked < count;
            (
                bin_total,
                checked,
                count,
                mixed,
                false,
                format!("{count} item. {note}"),
            )
        } else {
            let mine = || {
                self.items
                    .iter()
                    .filter(|i| group_of(&i.target.name) == index)
            };
            let usable = mine().filter(|i| i.usable()).count();
            let picked = mine().filter(|i| i.checked).count();
            let mixed = picked > 0 && (picked < usable || mine().any(|i| !i.keep.is_empty()));
            let safe = mine().all(|i| i.target.level == Level::Aman);
            let total = mine().map(|i| i.bytes).sum();
            (total, picked, usable, mixed, safe, note.to_string())
        };
        let share = total as f32 / all_bytes.max(1) as f32;
        let stroke = if self.open == Some(index) {
            egui::Stroke::new(1.5_f32, PINK)
        } else {
            egui::Stroke::NONE
        };
        egui::Frame::new()
            .fill(CARD)
            .stroke(stroke)
            .corner_radius(12)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let label = if compact {
                    format!("{title}  ›")
                } else {
                    title.to_string()
                };
                let open = egui::Button::new(RichText::new(label).size(16.0).strong()).frame(false);
                if ui
                    .add(open)
                    .on_hover_text(t("Lihat isinya", "See what is inside"))
                    .clicked()
                {
                    self.open = Some(index);
                }
                ui.weak(note);
                ui.horizontal(|ui| {
                    let mut all = picked > 0;
                    let changed = ui
                        .add_enabled_ui(usable > 0, |ui| switch(ui, &mut all, mixed))
                        .inner
                        .changed();
                    if changed {
                        if index == 2 {
                            self.bin.iter_mut().for_each(|e| e.checked = all);
                        } else {
                            for item in &mut self.items {
                                if group_of(&item.target.name) == index {
                                    item.choose(all);
                                }
                            }
                        }
                    }
                    badge(ui, safe);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(human(total)).size(16.0));
                    });
                });
                ui.add(egui::ProgressBar::new(share).desired_height(4.0).fill(PINK));
            });
        ui.add_space(2.0);
    }

    /// Isi satu kategori: tabel file, atau daftar Recycle Bin.
    fn detail(&mut self, ui: &mut egui::Ui, index: usize, compact: bool) {
        let [title, title_en, note, note_en] = GROUPS[index];
        ui.horizontal(|ui| {
            if compact && ui.button(t("‹ Kembali", "‹ Back")).clicked() {
                self.open = None;
            }
            ui.label(RichText::new(t(title, title_en)).size(24.0).strong());
        });
        ui.weak(t(note, note_en));
        ui.add_space(6.0);
        if index != 2 {
            return self.table(ui, index);
        }
        if self.bin.is_empty() {
            ui.weak(t("Recycle Bin kosong.", "The Recycle Bin is empty."));
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("tabel")
            .auto_shrink(false)
            .show(ui, |ui| bin::rows(ui, &mut self.bin));
    }

    /// Tabel file: Nama, Folder, Diubah, Ukuran. Hanya isinya yang digulir.
    fn table(&mut self, ui: &mut egui::Ui, index: usize) {
        let mut rows = Vec::new();
        for (i, item) in self
            .items
            .iter()
            .enumerate()
            .filter(|(_, it)| group_of(&it.target.name) == index)
        {
            rows.push(Row::Head(i));
            if !item.expanded {
                continue;
            }
            if item.files.is_empty() {
                rows.push(Row::Empty);
            }
            rows.extend((0..item.files.len().min(SHOWN)).map(|f| Row::File(i, f)));
            if item.files.len() > SHOWN {
                rows.push(Row::More(item.files.len() - SHOWN));
            }
        }
        let widths = columns(ui.available_width());
        let span: f32 = widths.iter().sum::<f32>() + 24.0;
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 0.0);
        ui.horizontal(|ui| {
            let names = [
                t("Nama", "Name"),
                t("Folder", "Folder"),
                t("Diubah", "Modified"),
                t("Ukuran", "Size"),
            ];
            for (width, name) in widths.into_iter().zip(names) {
                if width > 0.0 {
                    cell(ui, width, |ui| {
                        ui.label(RichText::new(name).small().strong());
                    });
                }
            }
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("tabel")
            .auto_shrink(false)
            .show_rows(ui, ROW, rows.len(), |ui, range| {
                for row in &rows[range] {
                    ui.horizontal(|ui| match row {
                        Row::Head(i) => {
                            let item = &mut self.items[*i];
                            let safe = item.usable();
                            let mut on = item.checked;
                            let mut changed = false;
                            cell(ui, widths[0], |ui| {
                                let arrow = if item.expanded { "▼" } else { "▶" };
                                let fold =
                                    egui::Button::new(RichText::new(arrow).small()).frame(false);
                                let tip = if item.expanded {
                                    t("Tutup daftar file", "Hide files")
                                } else {
                                    t("Buka daftar file", "Show files")
                                };
                                if ui.add(fold).on_hover_text(tip).clicked() {
                                    item.expanded = !item.expanded;
                                }
                                let name = RichText::new(lang::tr(&item.target.name)).strong();
                                let check = egui::Checkbox::new(&mut on, name)
                                    .indeterminate(item.checked && !item.keep.is_empty());
                                changed = ui
                                    .add_enabled(safe, check)
                                    .on_hover_text(item.target.path.display().to_string())
                                    .changed();
                            });
                            if widths[1] > 0.0 {
                                cell(ui, widths[1], |ui| {
                                    ui.weak(item.target.path.display().to_string());
                                });
                            }
                            cell(ui, widths[2], |_| {});
                            cell(ui, widths[3], |ui| {
                                ui.label(RichText::new(human(item.bytes)).strong());
                            });
                            if changed {
                                item.choose(on);
                            }
                        }
                        Row::File(i, f) => {
                            let item = &mut self.items[*i];
                            let safe = item.usable();
                            let (size, path) = (item.files[*f].0, item.files[*f].1.clone());
                            let time = item.modified(&path);
                            let mut on = item.checked && !item.keep.contains(&path);
                            let name = path.file_name().unwrap_or_default().to_string_lossy();
                            let mut changed = false;
                            cell(ui, widths[0], |ui| {
                                ui.add_space(16.0);
                                let check = egui::Checkbox::new(&mut on, name.as_ref());
                                changed = ui
                                    .add_enabled(safe, check)
                                    .on_hover_text(path.display().to_string())
                                    .changed();
                            });
                            if widths[1] > 0.0 {
                                let folder = folder_of(&item.target.path, &path);
                                cell(ui, widths[1], |ui| {
                                    ui.weak(folder);
                                });
                            }
                            cell(ui, widths[2], |ui| {
                                ui.weak(age(time));
                            });
                            cell(ui, widths[3], |ui| {
                                ui.weak(human(size));
                            });
                            if changed {
                                item.set_file(path, on);
                            }
                        }
                        Row::More(count) => cell(ui, span, |ui| {
                            ui.weak(tf!(
                                "Dan {} file kecil lainnya, ikut pilihan lokasi ini.",
                                "And {} smaller files, following this location.",
                                count
                            ));
                        }),
                        Row::Empty => cell(ui, span, |ui| {
                            ui.weak(t(
                                "Kosong, atau tidak bisa dibaca.",
                                "Empty, or cannot be read.",
                            ));
                        }),
                    });
                }
            });
    }
}

/// Folder file, dimulai dari nama folder lokasinya.
fn folder_of(root: &Path, file: &Path) -> String {
    let parent = file.parent().unwrap_or(file);
    let inside = parent.strip_prefix(root).unwrap_or(parent);
    match root.file_name() {
        Some(base) if inside.as_os_str().is_empty() => base.to_string_lossy().into_owned(),
        Some(base) => Path::new(base).join(inside).display().to_string(),
        None => parent.display().to_string(),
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
        let picked: u64 = self.items.iter().map(Item::picked).sum::<u64>() + bin::picked(&self.bin);

        let screen = Screen::of(ctx.content_rect().width());
        let (menu_width, margin) = match screen {
            Screen::Compact => (72.0, 8),
            _ => (210.0, 14),
        };
        egui::Panel::left("menu")
            .resizable(false)
            .exact_size(menu_width)
            .frame(egui::Frame::new().fill(SIDE).inner_margin(margin))
            .show_inside(ui, |ui| {
                let before = self.page;
                sidebar(ui, &mut self.page, screen);
                ui.add_space(24.0);
                let lang_button = if screen == Screen::Compact {
                    egui::Button::new(RichText::new("ID/EN").small()).small()
                } else {
                    egui::Button::new("ID / EN")
                };
                if ui.add(lang_button).clicked() {
                    lang::toggle();
                    self.status.clear();
                }
                if before != self.page {
                    self.confirm = false;
                    match self.page {
                        Page::Restore => self.sessions = restore::sessions(),
                        Page::History => self.reports = history::list(),
                        _ => {}
                    }
                }
            });
        let page = egui::Frame::new().fill(BACK).inner_margin(20);
        egui::CentralPanel::default()
            .frame(page)
            .show_inside(ui, |ui| {
                match self.page {
                    Page::Restore => return self.restore_view(ui, busy),
                    Page::History => {
                        ui.label(RichText::new(t("Riwayat", "History")).size(24.0).strong());
                        egui::ScrollArea::vertical()
                            .auto_shrink(false)
                            .show(ui, |ui| history::show(ui, &self.reports));
                        return;
                    }
                    Page::Clean => {}
                }
                ui.add_enabled_ui(!busy, |ui| {
                    ui.horizontal(|ui| {
                        let before = self.full;
                        ui.selectable_value(&mut self.full, false, "Fast cleanup");
                        ui.selectable_value(&mut self.full, true, "Full cleanup");
                        if before != self.full {
                            self.confirm = false;
                            self.update_confirm = false;
                            self.status.clear();
                            self.scan(&ctx);
                        }
                    });
                });
                ui.weak(if self.full {
                    t(
                        "Ditambah log, laporan error, cache shader, dan sampah ngoding.",
                        "Adds logs, error reports, shader cache, and developer junk.",
                    )
                } else {
                    t(
                        "Sampah umum: file sementara, browser, dan Recycle Bin.",
                        "Common junk: temporary files, browsers, and Recycle Bin.",
                    )
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(human(picked)).size(32.0).strong());
                    ui.weak(t("dipilih", "selected"));
                    if busy {
                        ui.spinner();
                    } else if ui.button(t("Cek lagi", "Scan again")).clicked() {
                        self.status.clear();
                        self.scan(&ctx);
                    }
                });
                if !self.status.is_empty() {
                    ui.label(&self.status);
                }
                ui.collapsing(
                    t("Nama di laporan (opsional)", "Names on report (optional)"),
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.label(t("Teknisi", "Technician"));
                            ui.text_edit_singleline(&mut self.technician);
                        });
                        ui.horizontal(|ui| {
                            ui.label(t("Konsumen", "Customer"));
                            ui.text_edit_singleline(&mut self.customer);
                        });
                    },
                );
                if self.full {
                    self.update_row(ui, busy);
                }
                let height = (ui.available_height() - 52.0).max(0.0);
                let enabled = !busy && !self.confirm;
                ui.add_enabled_ui(enabled, |ui| {
                    self.body(ui, screen == Screen::Compact, height, !busy);
                });
                ui.horizontal(|ui| {
                    let size = egui::vec2(160.0, 36.0);
                    if self.confirm {
                        ui.label(t(
                            "Yakin? Recycle Bin dan \"Aman\" dihapus permanen.",
                            "Sure? Recycle Bin and \"Safe\" items are deleted forever.",
                        ));
                        let yes = egui::Button::new(t("Yakin, sikat", "Yes, do it"))
                            .fill(PINK)
                            .min_size(size);
                        if ui.add(yes).clicked() {
                            self.confirm = false;
                            self.clean(&ctx);
                        }
                        if ui.button(t("Nggak jadi", "Never mind")).clicked() {
                            self.confirm = false;
                        }
                    } else {
                        let go = egui::Button::new(
                            RichText::new(t("Gas bersihin", "Clean it up")).color(Color32::BLACK),
                        )
                        .fill(PINK)
                        .min_size(size);
                        if ui
                            .add_enabled(
                                !busy && (picked > 0 || self.bin.iter().any(|e| e.checked)),
                                go,
                            )
                            .clicked()
                        {
                            self.confirm = true;
                        }
                    }
                });
            });
    }
}

/// Ikon berlian pink, digambar dari kode.
fn icon() -> egui::IconData {
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64i32 {
        for x in 0..64i32 {
            let alpha = if (x - 32).abs() + (y - 32).abs() < 30 {
                255
            } else {
                0
            };
            rgba.extend([0xFF, 0x4F, 0xA3, alpha]);
        }
    }
    egui::IconData {
        rgba,
        width: 64,
        height: 64,
    }
}

/// Tutup konsol hanya jika dibuka lewat klik dua kali (tidak dipakai proses lain).
#[cfg(windows)]
fn hide_console() {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        fn FreeConsole() -> i32;
    }
    let mut list = [0u32; 2];
    // SAFETY: buffer berisi dua elemen sesuai jumlah yang diberikan.
    unsafe {
        if GetConsoleProcessList(list.as_mut_ptr(), 2) == 1 {
            FreeConsole();
        }
    }
}

#[cfg(not(windows))]
fn hide_console() {}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Massbit")
            .with_icon(icon())
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size([640.0, 440.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Massbit",
        options,
        Box::new(|creation| {
            hide_console();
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
    fn lebar_jendela_dibagi_tiga_golongan() {
        assert_eq!(Screen::of(640.0), Screen::Compact);
        assert_eq!(Screen::of(899.9), Screen::Compact);
        assert_eq!(Screen::of(900.0), Screen::Medium);
        assert_eq!(Screen::of(1399.9), Screen::Medium);
        assert_eq!(Screen::of(1400.0), Screen::Wide);
    }

    #[test]
    fn umur_file_dibagi_per_golongan() {
        assert_eq!(Age::of(0), Age::Today);
        assert_eq!(Age::of(1), Age::Yesterday);
        assert_eq!(Age::of(29), Age::Days(29));
        assert_eq!(Age::of(30), Age::Months(1));
        assert_eq!(Age::of(364), Age::Months(12));
        assert_eq!(Age::of(365), Age::Years(1));
    }

    #[test]
    fn kolom_tabel_menyesuaikan_lebar() {
        let wide = columns(800.0);
        assert!(wide.iter().all(|w| *w > 0.0));
        let narrow = columns(400.0);
        assert_eq!(narrow[1], 0.0);
        assert!(narrow[0] >= 80.0);
    }

    #[test]
    fn folder_dimulai_dari_nama_lokasi() {
        let root = Path::new("data").join("Temp");
        assert_eq!(folder_of(&root, &root.join("a.tmp")), "Temp");
        let deep = root.join("x").join("y.tmp");
        let want = Path::new("Temp").join("x").display().to_string();
        assert_eq!(folder_of(&root, &deep), want);
    }

    #[test]
    fn centang_satu_file_di_lokasi_belum_dipilih() {
        let mut item = Item {
            target: Target {
                level: Level::Aman,
                name: "uji".into(),
                path: PathBuf::from("uji"),
                prefix: None,
            },
            bytes: 30,
            checked: false,
            files: vec![(20, "uji/a".into()), (10, "uji/b".into())],
            keep: HashSet::new(),
            times: HashMap::new(),
            expanded: false,
        };
        item.set_file("uji/a".into(), true);
        assert_eq!(item.selected(), vec![PathBuf::from("uji/a")]);
        item.set_file("uji/a".into(), false);
        assert!(!item.checked);
    }

    fn contoh_jendela() -> Window {
        let mut window = Window::default();
        for (name, level) in [
            ("Chrome cache", Level::Aman),
            ("File sementara", Level::Aman),
            ("npm cache", Level::HatiHati),
        ] {
            window.items.push(Item {
                target: Target {
                    level,
                    name: name.into(),
                    path: PathBuf::from("uji").join(name),
                    prefix: None,
                },
                bytes: 300,
                checked: false,
                files: (0..150u64)
                    .map(|n| (n, PathBuf::from("uji").join(name).join(format!("f{n}"))))
                    .collect(),
                keep: HashSet::new(),
                times: HashMap::new(),
                expanded: false,
            });
        }
        window
    }

    /// Satu frame isi halaman Bersih-bersih; mengembalikan lebar yang terpakai.
    fn gambar(
        ctx: &egui::Context,
        window: &mut Window,
        size: egui::Vec2,
        events: Vec<egui::Event>,
    ) -> f32 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let compact = Screen::of(size.x) == Screen::Compact;
        let _ = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show_inside(ui, |ui| {
                window.body(ui, compact, size.y - 60.0, true);
            });
        });
        ctx.globally_used_rect().width()
    }

    /// Menggambar di banyak ukuran; isi tidak boleh keluar dari jendela.
    #[test]
    fn isi_tidak_melebihi_lebar_jendela() {
        let mut window = contoh_jendela();
        let ctx = egui::Context::default();
        for width in (400..=2600).step_by(100) {
            let size = egui::vec2(width as f32, 800.0);
            for _ in 0..3 {
                let used = gambar(&ctx, &mut window, size, vec![]);
                assert!(used <= size.x + 1.0, "lebar {width}: terpakai {used}");
            }
            window
                .items
                .iter_mut()
                .for_each(|i| i.expanded = width % 200 == 0);
            for _ in 0..2 {
                for index in [0, 1, 3] {
                    window.open = Some(index);
                    let used = gambar(&ctx, &mut window, size, vec![]);
                    assert!(used <= size.x + 1.0, "lebar {width}: terpakai {used}");
                }
            }
        }
    }

    /// Kartu harus bisa diklik di jendela lebar, bukan hanya di jendela sempit.
    #[test]
    fn kartu_bisa_dipilih_di_jendela_lebar() {
        let mut window = contoh_jendela();
        let ctx = egui::Context::default();
        let size = egui::vec2(1100.0, 700.0);
        gambar(&ctx, &mut window, size, vec![]);
        let mut seen = HashSet::new();
        for y in (30..600).step_by(10) {
            let pos = egui::pos2(260.0, y as f32);
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            gambar(
                &ctx,
                &mut window,
                size,
                vec![egui::Event::PointerMoved(pos)],
            );
            gambar(&ctx, &mut window, size, vec![button(true)]);
            gambar(&ctx, &mut window, size, vec![button(false)]);
            seen.extend(window.open);
        }
        assert!(seen.len() >= 3, "kategori yang bisa dipilih: {seen:?}");
    }

    #[test]
    fn lokasi_tertutup_tidak_menampilkan_filenya() {
        let mut window = contoh_jendela();
        let ctx = egui::Context::default();
        let size = egui::vec2(1100.0, 700.0);
        window.open = Some(0);
        gambar(&ctx, &mut window, size, vec![]);
        assert!(window.items.iter().all(|i| !i.expanded));
    }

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
            times: HashMap::new(),
            expanded: false,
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
