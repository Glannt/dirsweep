//! System tab: temp and global dev caches from the core allowlist.

use crate::icons::{self, Icon};
use crate::ui_util::reveal;
use dirsweep_core::system::{Action, Env, Item, items, measure_items, run};
use dirsweep_core::util::fmt_bytes;
use eframe::egui;
use std::sync::mpsc::{Receiver, Sender, channel};

enum Msg {
    Items(Vec<Item>),
    Ran {
        label: &'static str,
        result: Result<String, String>,
    },
}

#[derive(Clone, Copy)]
enum LogKind {
    Start,
    Ok,
    Err,
}

pub struct SystemTab {
    items: Vec<Item>,
    loading: bool,
    /// Measuring walks many GB, so it starts the first time the tab is shown, not at app launch.
    started: bool,
    running: bool,
    confirm: Option<usize>,
    log: Vec<(LogKind, String)>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    ctx: egui::Context,
}

/// Height of the log area under the cards.
const LOG_H: f32 = 150.0;

impl SystemTab {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = channel();
        Self {
            items: vec![],
            loading: false,
            started: false,
            running: false,
            confirm: None,
            log: vec![],
            tx,
            rx,
            ctx,
        }
    }

    fn refresh(&mut self) {
        self.loading = true;
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let mut its = items(&Env::from_os());
            measure_items(&mut its);
            let _ = tx.send(Msg::Items(its));
            ctx.request_repaint();
        });
    }

    fn run_item(&mut self, i: usize) {
        self.running = true;
        let item = self.items[i].clone();
        self.log.push((
            LogKind::Start,
            format!("{}: {}", item.label, item.describe()),
        ));
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let result = run(&item).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::Ran {
                label: item.label,
                result,
            });
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Items(its) => {
                    self.items = its;
                    self.loading = false;
                }
                Msg::Ran { label, result } => {
                    self.running = false;
                    match result {
                        Ok(text) => self
                            .log
                            .push((LogKind::Ok, format!("{label}: {}", text.trim()))),
                        Err(e) => self.log.push((LogKind::Err, format!("{label}: {e}"))),
                    }
                    self.refresh();
                }
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        if !self.started {
            self.started = true;
            self.refresh();
        }
        ui.horizontal_wrapped(|ui| {
            if icons::button_enabled(ui, !self.loading && !self.running, Icon::Refresh, "Đo lại")
                .clicked()
            {
                self.refresh();
            }
            if self.loading || self.running {
                ui.spinner();
                ui.label(if self.running {
                    "Đang chạy..."
                } else {
                    "Đang đo dung lượng..."
                });
            }
            let total: u64 = self.items.iter().filter_map(|i| i.bytes).sum();
            ui.label(egui::RichText::new(format!("Tổng: {}", fmt_bytes(total))).strong());
        });
        ui.label(
            egui::RichText::new("Chỉ đụng tới các đường dẫn cố định dưới đây. Lệnh được hiện nguyên văn trước khi chạy.")
                .weak(),
        );
        ui.add_space(4.0);

        // Cards on top, a fixed-height log below. Nested panels misplace themselves inside a tab.
        let cards_h = (ui.available_height() - LOG_H).max(120.0);
        egui::ScrollArea::vertical()
            .id_salt("syscards")
            .max_height(cards_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut clicked = None;
                for (i, it) in self.items.iter().enumerate() {
                    if let Some(action) = card(ui, it, self.running) {
                        clicked = Some((i, action));
                    }
                    ui.add_space(6.0);
                }
                match clicked {
                    Some((i, CardAction::Run)) => {
                        let it = &self.items[i];
                        if matches!(it.action, Action::OpenUri(_)) {
                            self.log.push((LogKind::Start, it.describe()));
                            let _ = run(it);
                        } else {
                            self.confirm = Some(i);
                        }
                    }
                    Some((_, CardAction::Reveal(p))) => reveal(&p),
                    None => {}
                }
            });
        ui.separator();
        self.log_ui(ui);
        self.confirm_ui(ui);
    }

    fn log_ui(&self, ui: &mut egui::Ui) {
        ui.strong("Nhật ký");
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .auto_shrink(false)
            .id_salt("syslog")
            .show(ui, |ui| {
                if self.log.is_empty() {
                    ui.label(egui::RichText::new("Chưa chạy gì.").weak());
                }
                for (kind, text) in &self.log {
                    ui.horizontal_top(|ui| {
                        let v = ui.visuals();
                        let (icon, tint) = match kind {
                            LogKind::Start => (Icon::Eraser, v.weak_text_color()),
                            LogKind::Ok => {
                                (Icon::CircleCheck, egui::Color32::from_rgb(0x4c, 0xc3, 0x8a))
                            }
                            LogKind::Err => (Icon::CircleX, v.error_fg_color),
                        };
                        icons::show(ui, icon, tint);
                        ui.add(egui::Label::new(egui::RichText::new(text).monospace()).wrap());
                    });
                }
            });
    }

    fn confirm_ui(&mut self, ui: &mut egui::Ui) {
        let Some(i) = self.confirm else { return };
        let it = &self.items[i];
        let (label, desc) = (it.label, it.describe());
        let mut decision = None;
        let modal = egui::Modal::new(egui::Id::unique("sys-confirm")).show(ui.ctx(), |ui| {
            ui.set_max_width(560.0);
            ui.heading(format!("Dọn: {label}"));
            ui.add_space(4.0);
            command_box(ui, &desc);
            ui.add_space(4.0);
            ui.label("Thao tác này xóa vĩnh viễn (không qua Thùng rác).");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Hủy").clicked() {
                    decision = Some(false);
                }
                if icons::button(ui, Icon::Eraser, "Chạy").clicked() {
                    decision = Some(true);
                }
            });
        });
        if modal.should_close() {
            decision.get_or_insert(false);
        }
        match decision {
            Some(true) => {
                self.confirm = None;
                self.run_item(i);
            }
            Some(false) => self.confirm = None,
            None => {}
        }
    }
}

enum CardAction {
    Run,
    Reveal(std::path::PathBuf),
}

/// Monospace box for the exact command or path list that will run. Wraps to the width given.
fn command_box(ui: &mut egui::Ui, text: &str) {
    egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(text).monospace().size(12.0)).wrap());
        });
}

/// One item as a full-width card: title, note and command on the left (wrapping),
/// size and buttons on the right.
fn card(ui: &mut egui::Ui, it: &Item, running: bool) -> Option<CardAction> {
    let mut out = None;
    let missing_tool = matches!(it.action, Action::Command { .. }) && it.tool.is_none();
    egui::Frame::group(ui.style())
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Header: title shrinks (truncated) so size and buttons always stay visible on the right.
            egui::Sides::new()
                .shrink_left()
                .truncate()
                .height(26.0)
                .show(
                    ui,
                    |ui| {
                        let mut title = egui::RichText::new(it.label).strong().size(15.0);
                        if !it.exists {
                            title = title.weak();
                        }
                        ui.label(title);
                    },
                    |ui| {
                        if let Some(p) = it.paths.iter().find(|p| p.exists())
                            && icons::icon_button(ui, Icon::FolderOpen, "Mở trong Explorer")
                                .clicked()
                        {
                            out = Some(CardAction::Reveal(p.clone()));
                        }
                        if it.runnable() {
                            let (icon, label) = match it.action {
                                Action::OpenUri(_) => (Icon::ExternalLink, "Mở"),
                                _ => (Icon::Eraser, "Dọn"),
                            };
                            if icons::button_enabled(ui, !running, icon, label).clicked() {
                                out = Some(CardAction::Run);
                            }
                        }
                        let size = match (it.exists, it.bytes) {
                            (false, _) => egui::RichText::new("không có").weak(),
                            (true, Some(b)) => {
                                egui::RichText::new(fmt_bytes(b)).strong().size(15.0)
                            }
                            (true, None) => egui::RichText::new("…").weak(),
                        };
                        ui.label(size).on_hover_text(
                            it.paths
                                .iter()
                                .map(|p| p.display().to_string())
                                .collect::<Vec<_>>()
                                .join("\n"),
                        );
                    },
                );
            if !it.note.is_empty() {
                ui.label(egui::RichText::new(it.note).small().weak());
            }
            ui.add_space(2.0);
            command_box(ui, &it.describe());
            if missing_tool && it.exists {
                ui.horizontal(|ui| {
                    let warn = ui.visuals().warn_fg_color;
                    icons::show(ui, Icon::Warning, warn);
                    ui.label(
                        egui::RichText::new("Không tìm thấy công cụ trong PATH")
                            .small()
                            .color(warn),
                    );
                });
            }
        });
    out
}
