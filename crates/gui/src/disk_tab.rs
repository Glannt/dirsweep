//! Disk usage tab: size of each child of a folder, one level at a time. Read-only: no delete.

use crate::icons::{self, Icon};
use crate::ui_util::reveal;
use dirsweep_core::usage::{Entry, children};
use dirsweep_core::util::fmt_bytes;
use eframe::egui;
use egui_extras::{Column, TableBuilder};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

enum Msg {
    Entry(PathBuf, Entry),
    Done(PathBuf, Result<bool, String>),
}

#[derive(Default)]
struct Level {
    /// Largest first; re-sorted when entries arrive, not per frame.
    entries: Vec<Entry>,
    complete: bool,
    error: Option<String>,
}

pub struct DiskTab {
    drives: Vec<PathBuf>,
    current: Option<PathBuf>,
    /// shortcut: keeps every visited level until the app closes; fine for manual browsing,
    /// add an LRU if someone scripts deep walks.
    levels: HashMap<PathBuf, Level>,
    measuring: Option<PathBuf>,
    cancel: Arc<AtomicBool>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    ctx: egui::Context,
}

impl Drop for DiskTab {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl DiskTab {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = channel();
        Self {
            drives: ('A'..='Z')
                .map(|c| PathBuf::from(format!("{c}:\\")))
                .filter(|p| p.is_dir())
                .collect(),
            current: None,
            levels: HashMap::new(),
            measuring: None,
            cancel: Arc::new(AtomicBool::new(false)),
            tx,
            rx,
            ctx,
        }
    }

    /// Shows `dir`, measuring it unless a finished result is cached (or `force`).
    fn open(&mut self, dir: PathBuf, force: bool) {
        self.current = Some(dir.clone());
        if !force && self.levels.get(&dir).is_some_and(|l| l.complete) {
            return;
        }
        // One walk at a time: the old one stops between folders, its level stays partial.
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::new(AtomicBool::new(false));
        self.levels.insert(dir.clone(), Level::default());
        self.measuring = Some(dir.clone());
        let (tx, ctx, cancel) = (self.tx.clone(), self.ctx.clone(), self.cancel.clone());
        std::thread::spawn(move || {
            let send = |e| {
                let _ = tx.send(Msg::Entry(dir.clone(), e));
                ctx.request_repaint();
            };
            let r = children(&dir, &cancel, &send).map_err(|e| e.to_string());
            let _ = tx.send(Msg::Done(dir, r));
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        let mut dirty = vec![];
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Entry(dir, e) => {
                    if let Some(l) = self.levels.get_mut(&dir) {
                        l.entries.push(e);
                        dirty.push(dir);
                    }
                }
                Msg::Done(dir, r) => {
                    if let Some(l) = self.levels.get_mut(&dir) {
                        match r {
                            Ok(done) => l.complete = done,
                            Err(e) => l.error = Some(e),
                        }
                    }
                    if self.measuring.as_ref() == Some(&dir) {
                        self.measuring = None;
                    }
                }
            }
        }
        dirty.sort();
        dirty.dedup();
        for d in dirty {
            if let Some(l) = self.levels.get_mut(&d) {
                l.entries.sort_by_key(|e| std::cmp::Reverse(e.bytes));
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let mut go: Option<(PathBuf, bool)> = None;
        ui.horizontal_wrapped(|ui| {
            for d in &self.drives {
                let img = icons::img(ui, Icon::HardDrive);
                let label = d.display().to_string();
                let selected = self.current.as_ref() == Some(d);
                if ui
                    .add(egui::Button::selectable(selected, (img, label)))
                    .clicked()
                {
                    go = Some((d.clone(), false));
                }
            }
            if icons::button(ui, Icon::FolderOpen, "Chọn thư mục...").clicked()
                && let Some(p) = rfd::FileDialog::new().pick_folder()
            {
                go = Some((p, false));
            }
        });
        ui.label(
            egui::RichText::new(
                "Chỉ xem dung lượng. Bấm vào thư mục để đi sâu. Không xóa gì ở tab này.",
            )
            .weak(),
        );
        ui.separator();

        let Some(cur) = self.current.clone() else {
            ui.label(egui::RichText::new("Chọn một ổ đĩa hoặc thư mục.").weak());
            self.apply(go);
            return;
        };
        let busy = self.measuring.as_ref() == Some(&cur);
        let level = self.levels.get(&cur);
        let total: u64 = level.map_or(0, |l| l.entries.iter().map(|e| e.bytes).sum());
        ui.horizontal_wrapped(|ui| {
            let parent = cur.parent().map(Path::to_path_buf);
            if icons::button_enabled(ui, parent.is_some(), Icon::ChevronUp, "Lên").clicked() {
                go = parent.map(|p| (p, false));
            }
            ui.label(egui::RichText::new(cur.display().to_string()).strong());
            ui.label(format!("· {}", fmt_bytes(total)));
            if busy {
                ui.spinner();
                ui.label(format!(
                    "Đang đo... {} mục",
                    level.map_or(0, |l| l.entries.len())
                ));
                if icons::button(ui, Icon::Stop, "Dừng").clicked() {
                    self.cancel.store(true, Ordering::Relaxed);
                }
            } else {
                match level {
                    Some(l) if l.error.is_some() => {
                        ui.colored_label(
                            ui.visuals().error_fg_color,
                            l.error.as_deref().unwrap_or(""),
                        );
                    }
                    Some(l) if !l.complete => {
                        ui.colored_label(ui.visuals().warn_fg_color, "Đã dừng: kết quả một phần");
                    }
                    _ => {}
                }
                if icons::button(ui, Icon::Refresh, "Đo lại").clicked() {
                    go = Some((cur.clone(), true));
                }
            }
        });
        ui.add_space(4.0);
        if let Some(l) = level {
            Self::table(ui, l, total, &mut go);
        }
        self.apply(go);
    }

    fn apply(&mut self, go: Option<(PathBuf, bool)>) {
        if let Some((p, force)) = go {
            self.open(p, force);
        }
    }

    fn table(ui: &mut egui::Ui, l: &Level, total: u64, go: &mut Option<(PathBuf, bool)>) {
        let row_h = ui.text_style_height(&egui::TextStyle::Body) + 8.0;
        let max = l.entries.first().map_or(1, |e| e.bytes.max(1));
        let text_c = ui.visuals().text_color();
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .column(Column::remainder().at_least(200.0).clip(true))
            .column(Column::initial(160.0))
            .column(Column::initial(90.0))
            .column(Column::initial(80.0))
            .column(Column::exact(32.0))
            .header(row_h, |mut h| {
                for label in ["Tên", "Tỉ lệ", "Dung lượng", "Số file", ""] {
                    h.col(|ui| {
                        ui.strong(label);
                    });
                }
            })
            .body(|body| {
                body.rows(row_h, l.entries.len(), |mut row| {
                    let e = &l.entries[row.index()];
                    let name = e.path.file_name().map_or_else(
                        || e.path.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    );
                    row.col(|ui| {
                        if e.is_dir {
                            let img = Icon::Folder.image(icons::SIZE, text_c);
                            let btn = egui::Button::new((img, name)).frame(false);
                            if ui.add(btn).on_hover_text("Bấm để xem bên trong").clicked() {
                                *go = Some((e.path.clone(), false));
                            }
                        } else {
                            ui.add(egui::Label::new(name).truncate());
                        }
                    });
                    row.col(|ui| {
                        let pct = if total > 0 {
                            e.bytes as f32 / total as f32
                        } else {
                            0.0
                        };
                        ui.add(
                            egui::ProgressBar::new(e.bytes as f32 / max as f32)
                                .desired_width(150.0)
                                .text(format!("{:.1}%", pct * 100.0)),
                        );
                    });
                    row.col(|ui| {
                        ui.label(fmt_bytes(e.bytes));
                    });
                    row.col(|ui| {
                        ui.label(e.files.to_string());
                    });
                    row.col(|ui| {
                        let btn = egui::Button::image(Icon::FolderOpen.image(icons::SIZE, text_c))
                            .frame(false);
                        if ui.add(btn).on_hover_text("Mở trong Explorer").clicked() {
                            reveal(&e.path);
                        }
                    });
                });
            });
    }
}
