//! Jendela sendiri: tampilan yang sama dengan terminal, font ikut dibundel.

use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

use eframe::egui;
use egui_ratatui::RataguiBackend;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::Terminal;
use soft_ratatui::embedded_graphics_unicodefonts::{mono_9x18_atlas, mono_9x18_bold_atlas};
use soft_ratatui::{EmbeddedGraphics, SoftBackend};

use crate::tui::{App, Message};

const CELL: egui::Vec2 = egui::vec2(9.0, 18.0);

struct Window {
    terminal: Terminal<RataguiBackend<EmbeddedGraphics>>,
    app: App,
    sender: Sender<Message>,
    receiver: Receiver<Message>,
}

impl Window {
    fn new() -> Self {
        let backend = SoftBackend::<EmbeddedGraphics>::new(
            100,
            32,
            mono_9x18_atlas(),
            Some(mono_9x18_bold_atlas()),
            None,
        );
        let terminal = Terminal::new(RataguiBackend::new("massbit", backend))
            .unwrap_or_else(|never| match never {});
        let (app, sender, receiver) = App::start();
        Self {
            terminal,
            app,
            sender,
            receiver,
        }
    }

    fn key(&mut self, code: KeyCode) {
        self.app
            .key(KeyEvent::new(code, KeyModifiers::NONE), &self.sender);
    }

    fn mouse(&mut self, kind: MouseEventKind, pos: egui::Pos2, origin: egui::Pos2) {
        let cell = (pos - origin) / CELL;
        if cell.x < 0.0 || cell.y < 0.0 {
            return;
        }
        let event = MouseEvent {
            kind,
            column: cell.x as u16,
            row: cell.y as u16,
            modifiers: KeyModifiers::NONE,
        };
        self.app.mouse(event, &self.sender);
    }

    fn input(&mut self, events: Vec<egui::Event>, origin: egui::Pos2) {
        for event in events {
            match event {
                egui::Event::Text(text) => {
                    for c in text.chars() {
                        self.key(KeyCode::Char(c));
                    }
                }
                egui::Event::Key {
                    key, pressed: true, ..
                } => {
                    let code = match key {
                        egui::Key::Enter => KeyCode::Enter,
                        egui::Key::Escape => KeyCode::Esc,
                        egui::Key::Backspace => KeyCode::Backspace,
                        egui::Key::ArrowUp => KeyCode::Up,
                        egui::Key::ArrowDown => KeyCode::Down,
                        egui::Key::ArrowLeft => KeyCode::Left,
                        egui::Key::ArrowRight => KeyCode::Right,
                        _ => continue,
                    };
                    self.key(code);
                }
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    ..
                } => self.mouse(MouseEventKind::Down(MouseButton::Left), pos, origin),
                egui::Event::MouseWheel { delta, .. } => {
                    let kind = if delta.y > 0.0 {
                        MouseEventKind::ScrollUp
                    } else {
                        MouseEventKind::ScrollDown
                    };
                    self.mouse(kind, origin, origin);
                }
                _ => {}
            }
        }
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.app.receive(&self.receiver, &self.sender);
        let app = &mut self.app;
        let _ = self.terminal.draw(|frame| app.draw(frame));
        app.tick = app.tick.wrapping_add(1);

        let response = ui.add(self.terminal.backend_mut());
        let events = ui.input(|i| i.events.clone());
        self.input(events, response.rect.min);

        // Jangan menutup di tengah proses bersih-bersih.
        if self.app.busy && ui.input(|i| i.viewport().close_requested()) {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if self.app.quit {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ui.ctx().request_repaint_after(Duration::from_millis(120));
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Color32::from_rgb(0x0F, 0x11, 0x17).to_normalized_gamma_f32()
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
            .with_inner_size([920.0, 600.0])
            .with_min_inner_size([720.0, 430.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Massbit",
        options,
        Box::new(|_| {
            hide_console();
            Ok(Box::new(Window::new()))
        }),
    )
}
