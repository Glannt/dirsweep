//! Leftovers tab: AppData folders matching no installed program. Read-only: no delete button.

use crate::icons::{self, Icon};
use crate::ui_util::{path_label, reveal};
use dirsweep_core::leftovers::{LeftoverReason, default_parents, find, installed_apps, list_dirs};
use dirsweep_core::size::measure;
use dirsweep_core::util::{fmt_age, fmt_bytes, plain_path};
use eframe::egui;
use egui_extras::{Column, TableBuilder};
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
        Self {
            rows: vec![],
            loading: false,
            rx: None,
            ctx,
        }
    }

    fn refresh(&mut self) {
        self.loading = true;
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let apps = installed_apps();
            let dirs = list_dirs(&default_parents());
            let mut rows: Vec<Row> = find(
                &dirs,
                &apps,
                SystemTime::now(),
                Duration::from_secs(90 * 86_400),
            )
            .into_iter()
            .map(|l| Row {
                bytes: measure(&l.path, false).bytes,
                idle_secs: l.idle_secs,
                reason: match l.reason {
                    LeftoverReason::NoMatchingApp => "không khớp phần mềm nào đã cài".into(),
                    LeftoverReason::LikelyDuplicateOf(p) => {
                        format!("nghi trùng với {}", plain_path(&p).display())
                    }
                },
                path: l.path,
            })
            .collect();
            rows.sort_by_key(|r| std::cmp::Reverse(r.bytes));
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
        ui.horizontal_wrapped(|ui| {
            if icons::button_enabled(ui, !self.loading, Icon::Search, "Kiểm tra").clicked() {
                self.refresh();
            }
            if self.loading {
                ui.spinner();
                ui.label("Đang đối chiếu với danh sách phần mềm đã cài...");
            } else if !self.rows.is_empty() {
                let total: u64 = self.rows.iter().map(|r| r.bytes).sum();
                ui.label(
                    egui::RichText::new(format!(
                        "{} thư mục · {}",
                        self.rows.len(),
                        fmt_bytes(total)
                    ))
                    .strong(),
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            icons::show(ui, Icon::Warning, ui.visuals().warn_fg_color);
            ui.label(
                egui::RichText::new(
                    "Chỉ gắn cờ để bạn tự xem. Tool không xóa gì ở tab này: đoán sai có thể làm hỏng phần mềm đang dùng.",
                )
                .weak(),
            );
        });
        ui.separator();
        if self.rows.is_empty() && !self.loading {
            ui.label(egui::RichText::new("Chưa có kết quả. Bấm Kiểm tra.").weak());
            return;
        }
        let row_h = ui.text_style_height(&egui::TextStyle::Body) + 8.0;
        let text_c = ui.visuals().text_color();
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .column(Column::remainder().at_least(240.0).clip(true))
            .column(Column::initial(90.0))
            .column(Column::initial(80.0))
            .column(Column::initial(300.0).clip(true))
            .column(Column::exact(32.0))
            .header(row_h, |mut h| {
                for label in ["Thư mục", "Dung lượng", "Bỏ không", "Lý do", ""] {
                    h.col(|ui| {
                        ui.strong(label);
                    });
                }
            })
            .body(|body| {
                body.rows(row_h, self.rows.len(), |mut row| {
                    let r = &self.rows[row.index()];
                    row.col(|ui| {
                        path_label(ui, &plain_path(&r.path).display().to_string(), &r.path)
                    });
                    row.col(|ui| {
                        ui.label(fmt_bytes(r.bytes));
                    });
                    row.col(|ui| {
                        ui.label(
                            r.idle_secs
                                .map_or("?".into(), |s| fmt_age(Duration::from_secs(s))),
                        );
                    });
                    row.col(|ui| {
                        ui.add(egui::Label::new(&r.reason).truncate());
                    });
                    row.col(|ui| {
                        if ui
                            .add(
                                egui::Button::image(Icon::FolderOpen.image(icons::SIZE, text_c))
                                    .frame(false),
                            )
                            .on_hover_text("Mở trong Explorer")
                            .clicked()
                        {
                            reveal(&r.path);
                        }
                    });
                });
            });
    }
}
