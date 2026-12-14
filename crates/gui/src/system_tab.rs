//! System tab: temp and global dev caches from the core allowlist.

use crate::ui_util::reveal;
use dirsweep_core::system::{Action, Env, Item, items, measure_items, run};
use dirsweep_core::util::fmt_bytes;
use eframe::egui;
use std::sync::mpsc::{Receiver, Sender, channel};

enum Msg {
    Items(Vec<Item>),
    Ran { label: &'static str, result: Result<String, String> },
}

pub struct SystemTab {
    items: Vec<Item>,
    loading: bool,
    running: bool,
    confirm: Option<usize>,
    log: Vec<String>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    ctx: egui::Context,
}

impl SystemTab {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = channel();
        let mut t = Self { items: vec![], loading: false, running: false, confirm: None, log: vec![], tx, rx, ctx };
        t.refresh();
        t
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
        self.log.push(format!("▶ {}: {}", item.label, item.describe()));
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let result = run(&item).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::Ran { label: item.label, result });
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
                        Ok(text) => self.log.push(format!("✔ {label}: {}", text.trim())),
                        Err(e) => self.log.push(format!("✖ {label}: {e}")),
                    }
                    self.refresh();
                }
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.add_enabled(!self.loading && !self.running, egui::Button::new("🔄 Đo lại")).clicked() {
                self.refresh();
            }
            if self.loading || self.running {
                ui.spinner();
                ui.label(if self.running { "Đang chạy..." } else { "Đang đo dung lượng..." });
            }
            let total: u64 = self.items.iter().filter_map(|i| i.bytes).sum();
            ui.label(format!("Tổng: {}", fmt_bytes(total)));
        });
        ui.label("Chỉ đụng tới các đường dẫn cố định dưới đây. Lệnh được hiện nguyên văn trước khi chạy.");
        ui.separator();
        let log_h = 140.0;
        egui::ScrollArea::vertical().max_height(ui.available_height() - log_h).show(ui, |ui| {
            egui::Grid::new("sys").striped(true).num_columns(4).spacing([16.0, 6.0]).show(ui, |ui| {
                ui.strong("Mục");
                ui.strong("Dung lượng");
                ui.strong("Sẽ làm");
                ui.strong("");
                ui.end_row();
                for (i, it) in self.items.iter().enumerate() {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(it.label).strong());
                        if !it.note.is_empty() {
                            ui.label(egui::RichText::new(it.note).small().weak());
                        }
                    });
                    ui.label(match (it.exists, it.bytes) {
                        (false, _) => "không có".to_string(),
                        (true, Some(b)) => fmt_bytes(b),
                        (true, None) => "…".to_string(),
                    });
                    let mut desc = it.describe();
                    if matches!(it.action, Action::Command { .. }) && it.tool.is_none() {
                        desc.push_str("  (không có trong PATH)");
                    }
                    ui.add(egui::Label::new(desc).wrap()).on_hover_text(
                        it.paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n"),
                    );
                    ui.horizontal(|ui| {
                        let label = match it.action {
                            Action::OpenUri(_) => "Mở",
                            _ => "Dọn",
                        };
                        if it.runnable() && ui.add_enabled(!self.running, egui::Button::new(label)).clicked() {
                            if matches!(it.action, Action::OpenUri(_)) {
                                self.confirm = None;
                                self.log.push(format!("▶ {}", it.describe()));
                                let _ = run(it);
                            } else {
                                self.confirm = Some(i);
                            }
                        }
                        if let Some(p) = it.paths.iter().find(|p| p.exists()) {
                            if ui.small_button("📂").on_hover_text("Mở trong Explorer").clicked() {
                                reveal(p);
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        });
        ui.separator();
        ui.label("Nhật ký");
        egui::ScrollArea::vertical().stick_to_bottom(true).id_salt("syslog").show(ui, |ui| {
            for l in &self.log {
                ui.add(egui::Label::new(egui::RichText::new(l).monospace()).wrap());
            }
        });
        if let Some(i) = self.confirm {
            let it = &self.items[i];
            let (label, desc) = (it.label, it.describe());
            let mut decision = None;
            let modal = egui::Modal::new(egui::Id::unique("sys-confirm")).show(ui.ctx(), |ui| {
                ui.set_max_width(560.0);
                ui.heading(format!("Dọn: {label}"));
                ui.label(egui::RichText::new(&desc).monospace());
                ui.label("Thao tác này xóa vĩnh viễn (không qua Thùng rác).");
                ui.horizontal(|ui| {
                    if ui.button("Hủy").clicked() {
                        decision = Some(false);
                    }
                    if ui.button("Chạy").clicked() {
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
}
