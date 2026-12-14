//! Leftovers tab: AppData folders matching no installed program. Read-only: no delete button.

use crate::ui_util::{path_label, reveal};
use dirsweep_core::leftovers::{LeftoverReason, default_parents, find, installed_apps, list_dirs};
use dirsweep_core::size::measure;
use dirsweep_core::util::{fmt_age, fmt_bytes, plain_path};
use eframe::egui;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, SystemTime};

struct Row {
    path: PathBuf,
    bytes: u64,
    idle_secs: Option<u64>,
    reason: String,
}

pub struct LeftoversTab {
    rows: Vec<Row>,
    loading: bool,
    rx: Option<Receiver<Vec<Row>>>,
    ctx: egui::Context,
}

impl LeftoversTab {
    pub fn new(ctx: egui::Context) -> Self {
        Self { rows: vec![], loading: false, rx: None, ctx }
    }

    fn refresh(&mut self) {
        self.loading = true;
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let apps = installed_apps();
            let dirs = list_dirs(&default_parents());
            let mut rows: Vec<Row> = find(&dirs, &apps, SystemTime::now(), Duration::from_secs(90 * 86_400))
                .into_iter()
                .map(|l| Row {
                    bytes: measure(&l.path, false).bytes,
                    idle_secs: l.idle_secs,
                    reason: match l.reason {
                        LeftoverReason::NoMatchingApp => "không khớp phần mềm nào đã cài".into(),
                        LeftoverReason::LikelyDuplicateOf(p) => format!("nghi trùng với {}", plain_path(&p).display()),
                    },
                    path: l.path,
                })
                .collect();
            rows.sort_by(|a, b| b.bytes.cmp(&a.bytes));
            let _ = tx.send(rows);
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        if let Some(rows) = self.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.rows = rows;
            self.loading = false;
            self.rx = None;
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.add_enabled(!self.loading, egui::Button::new("🔍 Kiểm tra")).clicked() {
                self.refresh();
            }
            if self.loading {
                ui.spinner();
                ui.label("Đang đối chiếu với danh sách phần mềm đã cài...");
            }
        });
        ui.label(
            "Chỉ gắn cờ để bạn tự xem. Tool không xóa gì ở tab này: đoán sai có thể làm hỏng phần mềm đang dùng.",
        );
        ui.separator();
        if self.rows.is_empty() && !self.loading {
            ui.label("Chưa có kết quả. Bấm Kiểm tra.");
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("leftovers").striped(true).num_columns(5).spacing([16.0, 6.0]).show(ui, |ui| {
                ui.strong("Thư mục");
                ui.strong("Dung lượng");
                ui.strong("Bỏ không");
                ui.strong("Lý do");
                ui.strong("");
                ui.end_row();
                for r in &self.rows {
                    path_label(ui, &plain_path(&r.path).display().to_string(), &r.path);
                    ui.label(fmt_bytes(r.bytes));
                    ui.label(r.idle_secs.map_or("?".into(), |s| fmt_age(Duration::from_secs(s))));
                    ui.label(&r.reason);
                    if ui.small_button("📂 Mở").clicked() {
                        reveal(&r.path);
                    }
                    ui.end_row();
                }
            });
        });
    }
}
