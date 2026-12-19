//! Project tab: scan roots, review candidates, delete the checked ones.

use crate::icons::{self, Icon};
use crate::ui_util::path_label;
use dirsweep_core::delete::{
    DeleteEvent, DeleteMode, DeleteOptions, DeleteSummary, default_log_path, delete_all,
    too_big_for_trash,
};
use dirsweep_core::preset::default_presets;
use dirsweep_core::util::{fmt_age, fmt_bytes, plain_path};
use dirsweep_core::{Candidate, Event, Note, Preset, ScanOptions, Tier, scan};
use eframe::egui;
use egui_extras::{Column, TableBuilder};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

const DAY: u64 = 86_400;
/// Rows of projects active more recently than this start unchecked.
const FRESH_DAYS: u64 = 30;

enum Msg {
    Scan(Event),
    RootFailed(PathBuf, String),
    ScanDone,
    Deleted(DeleteEvent),
    DeleteDone(DeleteSummary),
}

struct Row {
    c: Candidate,
    /// Lowercase path + kind, for the search box.
    key: String,
    checked: bool,
    deleted: bool,
    error: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortCol {
    Path,
    Kind,
    Size,
    Freed,
    Idle,
}

enum Busy {
    Idle,
    Scanning { dirs: u64 },
    Deleting { done: usize, total: usize },
}

pub struct ProjectTab {
    roots: Vec<PathBuf>,
    presets: Vec<(Preset, bool)>,
    min_freed_mb: u64,
    min_idle_days: u64,
    search: String,
    rows: Vec<Row>,
    index: HashMap<PathBuf, usize>,
    sort: (SortCol, bool),
    permanent: bool,
    confirm: bool,
    busy: Busy,
    status: String,
    scan_errors: Vec<String>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    cancel: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Default for ProjectTab {
    fn default() -> Self {
        let (tx, rx) = channel();
        let defaults = default_presets();
        let roots = [r"D:\WorkSpace"]
            .iter()
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
            .collect();
        Self {
            roots,
            presets: Preset::ALL
                .iter()
                .map(|&p| (p, defaults.contains(&p)))
                .collect(),
            min_freed_mb: 0,
            min_idle_days: 0,
            search: String::new(),
            rows: vec![],
            index: HashMap::new(),
            sort: (SortCol::Freed, true),
            permanent: false,
            confirm: false,
            busy: Busy::Idle,
            status: "Chọn thư mục rồi bấm Quét.".into(),
            scan_errors: vec![],
            tx,
            rx,
            cancel: Arc::new(AtomicBool::new(false)),
            worker: None,
        }
    }
}

impl Drop for ProjectTab {
    /// Closing the window mid-delete: stop between folders, let the log finish.
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

impl ProjectTab {
    fn is_busy(&self) -> bool {
        !matches!(self.busy, Busy::Idle)
    }

    fn start_scan(&mut self, ctx: &egui::Context) {
        self.rows.clear();
        self.index.clear();
        self.scan_errors.clear();
        self.cancel = Arc::new(AtomicBool::new(false));
        self.busy = Busy::Scanning { dirs: 0 };
        self.status = "Đang quét...".into();
        let opts = ScanOptions {
            presets: self
                .presets
                .iter()
                .filter(|(_, on)| *on)
                .map(|(p, _)| *p)
                .collect(),
            measure: true,
            ..Default::default()
        };
        let (roots, tx, cancel, ctx) = (
            self.roots.clone(),
            self.tx.clone(),
            self.cancel.clone(),
            ctx.clone(),
        );
        self.worker = Some(std::thread::spawn(move || {
            for root in roots {
                let send = |e: Event| {
                    let _ = tx.send(Msg::Scan(e));
                    ctx.request_repaint();
                };
                if let Err(e) = scan(&root, &opts, &cancel, &send) {
                    let _ = tx.send(Msg::RootFailed(root, format!("{e:#}")));
                }
            }
            let _ = tx.send(Msg::ScanDone);
            ctx.request_repaint();
        }));
    }

    fn start_delete(&mut self, ctx: &egui::Context) {
        let picked: Vec<Candidate> = self
            .visible()
            .into_iter()
            .filter(|&i| self.rows[i].checked)
            .map(|i| self.rows[i].c.clone())
            .collect();
        if picked.is_empty() {
            return;
        }
        self.cancel = Arc::new(AtomicBool::new(false));
        self.busy = Busy::Deleting {
            done: 0,
            total: picked.len(),
        };
        let opts = DeleteOptions {
            jobs: 0,
            mode: if self.permanent {
                DeleteMode::Permanent
            } else {
                DeleteMode::Trash
            },
            log_path: default_log_path(SystemTime::now()),
        };
        let (tx, cancel, ctx) = (self.tx.clone(), self.cancel.clone(), ctx.clone());
        self.worker = Some(std::thread::spawn(move || {
            let send = |e: DeleteEvent| {
                let _ = tx.send(Msg::Deleted(e));
                ctx.request_repaint();
            };
            let summary = delete_all(&picked, &opts, &cancel, &send);
            let _ = tx.send(Msg::DeleteDone(summary));
            ctx.request_repaint();
        }));
    }

    /// Drains worker messages. Called every frame.
    pub fn poll(&mut self, _ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Scan(Event::Found(c)) => {
                    let checked = c.idle_secs.is_some_and(|s| s >= FRESH_DAYS * DAY);
                    self.index.insert(c.path.clone(), self.rows.len());
                    let key =
                        format!("{} {}", plain_path(&c.path).display(), c.kind).to_lowercase();
                    self.rows.push(Row {
                        c,
                        key,
                        checked,
                        deleted: false,
                        error: None,
                    });
                }
                Msg::Scan(Event::Measured { path, m }) => {
                    if let Some(&i) = self.index.get(&path) {
                        let row = &mut self.rows[i];
                        row.c.apply(m);
                        if row.c.notes.contains(&Note::Hardlink) {
                            row.checked = false;
                        }
                    }
                }
                Msg::Scan(Event::Progress { dirs }) => self.busy = Busy::Scanning { dirs },
                Msg::RootFailed(root, e) => {
                    self.status = format!("Lỗi {}: {e}", root.display());
                    self.scan_errors.push(self.status.clone());
                }
                Msg::ScanDone => {
                    self.busy = Busy::Idle;
                    self.worker.take().map(JoinHandle::join);
                    let total: u64 = self.rows.iter().map(|r| r.c.freed).sum();
                    let stopped = self.cancel.load(Ordering::Relaxed);
                    self.status = scan_status(self.rows.len(), total, stopped, &self.scan_errors);
                }
                Msg::Deleted(e) => {
                    if let Busy::Deleting { done, .. } = &mut self.busy {
                        *done += 1;
                    }
                    let (path, err) = match e {
                        DeleteEvent::Deleted { path, .. } => (path, None),
                        DeleteEvent::Failed { path, error } => (path, Some(error)),
                    };
                    if let Some(&i) = self.index.get(&path) {
                        let row = &mut self.rows[i];
                        row.deleted = err.is_none();
                        row.checked = false;
                        row.error = err;
                    }
                }
                Msg::DeleteDone(s) => {
                    self.busy = Busy::Idle;
                    self.worker.take().map(JoinHandle::join);
                    self.status = format!(
                        "Đã xóa {} thư mục, giải phóng {}. Lỗi: {}.{}",
                        s.deleted.len(),
                        fmt_bytes(s.bytes_freed),
                        s.failures.len(),
                        s.log_path
                            .map(|p| format!(" Log: {}", p.display()))
                            .unwrap_or_default()
                    );
                }
            }
        }
    }

    fn visible(&self) -> Vec<usize> {
        let query = self.search.trim().to_lowercase();
        let mut v: Vec<usize> = (0..self.rows.len())
            .filter(|&i| {
                let c = &self.rows[i].c;
                (query.is_empty()
                    || query
                        .split_whitespace()
                        .all(|w| self.rows[i].key.contains(w)))
                    && (!c.measured || c.freed >= self.min_freed_mb * 1024 * 1024)
                    && (self.min_idle_days == 0
                        || c.idle_secs.is_some_and(|s| s >= self.min_idle_days * DAY))
            })
            .collect();
        let (col, desc) = self.sort;
        v.sort_by(|&a, &b| {
            let (a, b) = (&self.rows[a].c, &self.rows[b].c);
            let o = match col {
                SortCol::Path => a.path.cmp(&b.path),
                SortCol::Kind => a.kind.cmp(&b.kind),
                SortCol::Size => a.bytes.cmp(&b.bytes),
                SortCol::Freed => a.freed.cmp(&b.freed),
                SortCol::Idle => a.idle_secs.cmp(&b.idle_secs),
            };
            if desc { o.reverse() } else { o }
        });
        v
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.toolbar(ui, &ctx);
        ui.separator();
        let visible = self.visible();
        let (n, freed) = visible
            .iter()
            .filter(|&&i| self.rows[i].checked && !self.rows[i].deleted)
            .fold((0, 0), |(n, f), &i| (n + 1, f + self.rows[i].c.freed));
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "Đã chọn {n} thư mục · {} giải phóng thật",
                    fmt_bytes(freed)
                ))
                .strong(),
            );
            ui.checkbox(&mut self.permanent, "Xóa vĩnh viễn (không qua Thùng rác)");
            let can = n > 0 && !self.is_busy();
            if icons::button_enabled(ui, can, Icon::Trash, "Xóa mục đã chọn...").clicked() {
                self.confirm = true;
            }
        });
        ui.label(&self.status);
        ui.horizontal(|ui| {
            icons::show(ui, Icon::Search, ui.visuals().weak_text_color());
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Tìm theo tên hoặc đường dẫn (vd: acc-soft target)")
                    .desired_width(360.0),
            );
            if !self.search.is_empty() && icons::icon_button(ui, Icon::X, "Xóa ô tìm").clicked()
            {
                self.search.clear();
            }
            ui.label(format!("{} / {} thư mục", visible.len(), self.rows.len()));
        });
        ui.separator();
        self.table(ui, &visible);
        if self.confirm {
            self.confirm_dialog(&ctx, &visible);
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Thư mục quét:");
            let mut remove = None;
            for (i, r) in self.roots.iter().enumerate() {
                let img = Icon::X.image(icons::SIZE, ui.visuals().text_color());
                let btn = egui::Button::new((r.display().to_string(), img));
                if ui.add(btn).on_hover_text("Bỏ thư mục này").clicked() {
                    remove = Some(i);
                }
            }
            if let Some(i) = remove {
                self.roots.remove(i);
            }
            if icons::button(ui, Icon::Plus, "Thêm...").clicked()
                && let Some(p) = rfd::FileDialog::new().pick_folder()
                && !self.roots.contains(&p)
            {
                self.roots.push(p);
            }
        });
        ui.horizontal_wrapped(|ui| {
            match self.busy {
                Busy::Idle => {
                    if icons::button_enabled(ui, !self.roots.is_empty(), Icon::Search, "Quét")
                        .clicked()
                    {
                        self.start_scan(ctx);
                    }
                }
                Busy::Scanning { dirs } => {
                    ui.spinner();
                    ui.label(format!("Đã duyệt {dirs} thư mục"));
                    if icons::button(ui, Icon::Stop, "Hủy").clicked() {
                        self.cancel.store(true, Ordering::Relaxed);
                    }
                }
                Busy::Deleting { done, total } => {
                    ui.add(
                        egui::ProgressBar::new(done as f32 / total.max(1) as f32)
                            .desired_width(200.0)
                            .text(format!("{done}/{total}")),
                    );
                    if icons::button(ui, Icon::Stop, "Dừng").clicked() {
                        self.cancel.store(true, Ordering::Relaxed);
                    }
                }
            }
            ui.separator();
            ui.label("Giải phóng ≥");
            ui.add(
                egui::DragValue::new(&mut self.min_freed_mb)
                    .suffix(" MB")
                    .range(0..=1_000_000),
            );
            ui.label("Bỏ không ≥");
            ui.add(
                egui::DragValue::new(&mut self.min_idle_days)
                    .suffix(" ngày")
                    .range(0..=10_000),
            );
            ui.menu_image_text_button(icons::img(ui, Icon::Sliders), "Preset", |ui| {
                for (p, on) in &mut self.presets {
                    ui.checkbox(on, p.name());
                }
            });
            if icons::button(ui, Icon::CheckAll, "Chọn tất cả").clicked() {
                for i in self.visible() {
                    let r = &mut self.rows[i];
                    r.checked = !r.deleted;
                }
            }
            if icons::button(ui, Icon::Square, "Bỏ chọn").clicked() {
                self.rows.iter_mut().for_each(|r| r.checked = false);
            }
        });
    }

    fn table(&mut self, ui: &mut egui::Ui, visible: &[usize]) {
        let warn = ui.visuals().warn_fg_color;
        let weak = ui.visuals().weak_text_color();
        let row_h = ui.text_style_height(&egui::TextStyle::Body) + 6.0;
        let mut sort_clicks = vec![];
        let sort = self.sort;
        let text_c = ui.visuals().text_color();
        // Header checkbox: select / clear every visible row that is not deleted yet.
        let selectable: Vec<usize> = visible
            .iter()
            .copied()
            .filter(|&i| !self.rows[i].deleted)
            .collect();
        let n_checked = selectable.iter().filter(|&&i| self.rows[i].checked).count();
        let mut all = !selectable.is_empty() && n_checked == selectable.len();
        let some = n_checked > 0 && !all;
        let mut toggled = false;
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .column(Column::exact(24.0))
            .column(Column::remainder().at_least(160.0).clip(true))
            .column(Column::initial(130.0).clip(true))
            .column(Column::initial(80.0))
            .column(Column::initial(80.0))
            .column(Column::initial(64.0))
            .column(Column::initial(100.0).clip(true))
            .column(Column::exact(64.0))
            .header(row_h, |mut h| {
                h.col(|ui| {
                    let cb = egui::Checkbox::without_text(&mut all).indeterminate(some);
                    toggled = ui
                        .add_enabled(!selectable.is_empty(), cb)
                        .on_hover_text("Chọn / bỏ chọn tất cả dòng đang hiện")
                        .changed();
                });
                for (label, col) in [
                    ("Đường dẫn", Some(SortCol::Path)),
                    ("Loại", Some(SortCol::Kind)),
                    ("Dung lượng", Some(SortCol::Size)),
                    ("Giải phóng", Some(SortCol::Freed)),
                    ("Bỏ không", Some(SortCol::Idle)),
                    ("Lý do", None),
                    ("Ghi chú", None),
                ] {
                    h.col(|ui| match col {
                        Some(c) => {
                            let text = egui::RichText::new(label).strong();
                            let btn = if sort.0 == c {
                                let chevron = if sort.1 { Icon::ChevronDown } else { Icon::ChevronUp };
                                egui::Button::new((text, chevron.image(14.0, text_c)))
                            } else {
                                egui::Button::new(text)
                            };
                            let btn = btn.frame(false).wrap_mode(egui::TextWrapMode::Extend);
                            if ui.add(btn).on_hover_text("Bấm để sắp xếp").clicked() {
                                sort_clicks.push(c);
                            }
                        }
                        None => {
                            ui.strong(label);
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(row_h, visible.len(), |mut row| {
                    let r = &mut self.rows[visible[row.index()]];
                    row.col(|ui| {
                        ui.add_enabled(!r.deleted, egui::Checkbox::without_text(&mut r.checked));
                    });
                    row.col(|ui| {
                        let shown = r.c.path.strip_prefix(&r.c.root).unwrap_or(&r.c.path).display().to_string();
                        let root_name = plain_path(&r.c.root).display().to_string();
                        let shown = format!("{}\\{shown}", root_name.rsplit('\\').next().unwrap_or(&root_name));
                        if r.deleted {
                            ui.label(egui::RichText::new(format!("{shown} (đã xóa)")).strikethrough().color(weak));
                        } else {
                            path_label(ui, &shown, &r.c.path);
                        }
                    });
                    row.col(|ui| {
                        if r.c.tier == Tier::Risky {
                            let tip = "Tên chung chung: chỉ nhận vì có .gitignore hoặc manifest (xem cột Lý do)";
                            ui.horizontal(|ui| {
                                icons::show(ui, Icon::Warning, warn).on_hover_text(tip);
                                ui.label(egui::RichText::new(&r.c.kind).color(warn)).on_hover_text(tip);
                            });
                        } else {
                            ui.label(&r.c.kind);
                        }
                    });
                    let measured = |v: String| if r.c.measured { v } else { "…".into() };
                    row.col(|ui| {
                        ui.label(measured(fmt_bytes(r.c.bytes)));
                    });
                    row.col(|ui| {
                        ui.label(measured(fmt_bytes(r.c.freed)));
                    });
                    row.col(|ui| {
                        ui.label(r.c.idle_secs.map_or("?".into(), |s| fmt_age(Duration::from_secs(s))));
                    });
                    row.col(|ui| {
                        let why = r.c.why.as_deref().map(|w| {
                            std::path::Path::new(w).file_name().map_or(w.to_string(), |f| f.to_string_lossy().into_owned())
                        });
                        let resp = ui.label(why.unwrap_or_else(|| "-".into()));
                        if let Some(w) = &r.c.why {
                            resp.on_hover_text(w);
                        }
                    });
                    row.col(|ui| {
                        ui.horizontal(|ui| {
                            for n in &r.c.notes {
                                let (icon, tip) = match n {
                                    Note::Hardlink => (Icon::Link, "hardlink: xóa gần như không giải phóng dung lượng"),
                                    Note::Cloud => (Icon::Cloud, "file OneDrive/cloud: xóa gần như không giải phóng dung lượng"),
                                };
                                icons::show(ui, icon, text_c).on_hover_text(tip);
                            }
                            if let Some(e) = &r.error {
                                icons::show(ui, Icon::CircleX, ui.visuals().error_fg_color);
                                ui.add(egui::Label::new(format!("lỗi: {e}")).truncate());
                            }
                        });
                    });
                });
            });
        if toggled {
            for &i in &selectable {
                self.rows[i].checked = all;
            }
        }
        for c in sort_clicks {
            self.sort = if self.sort.0 == c {
                (c, !self.sort.1)
            } else {
                (c, true)
            };
        }
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context, visible: &[usize]) {
        let mut picked: Vec<&Row> = visible
            .iter()
            .map(|&i| &self.rows[i])
            .filter(|r| r.checked && !r.deleted)
            .collect();
        picked.sort_by_key(|r| std::cmp::Reverse(r.c.freed));
        let total: u64 = picked.iter().map(|r| r.c.freed).sum();
        let count = picked.len();
        // Recycle Bin capacity is cached per drive in core, so this is cheap every frame.
        let too_big: Vec<(String, u64)> = too_big_for_trash(picked.iter().map(|r| &r.c))
            .into_iter()
            .map(|c| (plain_path(&c.path).display().to_string(), c.bytes))
            .collect();
        let top: Vec<String> = picked
            .iter()
            .take(5)
            .map(|r| {
                format!(
                    "{}  ({})",
                    plain_path(&r.c.path).display(),
                    fmt_bytes(r.c.freed)
                )
            })
            .collect();
        let mut go = false;
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("confirm-delete")).show(ctx, |ui| {
            ui.set_max_width(640.0);
            ui.heading("Xác nhận xóa");
            ui.label(format!(
                "{count} thư mục · {} giải phóng thật",
                fmt_bytes(total)
            ));
            if self.permanent {
                ui.label(
                    egui::RichText::new("XÓA VĨNH VIỄN: không khôi phục được.")
                        .color(ui.visuals().error_fg_color)
                        .strong(),
                );
            } else {
                ui.label("Chuyển vào Thùng rác (khôi phục được).");
            }
            if !self.permanent && !too_big.is_empty() {
                ui.add_space(6.0);
                let warn = ui.visuals().warn_fg_color;
                ui.horizontal_wrapped(|ui| {
                    icons::show(ui, Icon::Warning, warn);
                    ui.label(
                        egui::RichText::new(format!(
                            "{} thư mục lớn hơn sức chứa Thùng rác của ổ: sẽ KHÔNG bị xóa nếu không chọn xóa vĩnh viễn.",
                            too_big.len()
                        ))
                        .color(warn)
                        .strong(),
                    );
                });
                for (p, b) in too_big.iter().take(5) {
                    ui.label(format!("• {p}  ({})", fmt_bytes(*b)));
                }
                ui.checkbox(&mut self.permanent, "Xóa vĩnh viễn (không qua Thùng rác)");
            }
            ui.add_space(6.0);
            ui.label("Lớn nhất:");
            for t in &top {
                ui.label(format!("• {t}"));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Hủy").clicked() {
                    close = true;
                }
                let label = if self.permanent {
                    "Xóa vĩnh viễn"
                } else {
                    "Chuyển vào Thùng rác"
                };
                if icons::button(ui, Icon::Trash, label).clicked() {
                    go = true;
                }
            });
        });
        if modal.should_close() || close {
            self.confirm = false;
        }
        if go {
            self.confirm = false;
            self.start_delete(ctx);
        }
    }
}

/// Status line after a scan. A stopped scan or a failed root must not read like a full result.
fn scan_status(found: usize, freed: u64, stopped: bool, errors: &[String]) -> String {
    let mut s = if stopped {
        format!(
            "Đã dừng: kết quả một phần, {found} thư mục, {} giải phóng được.",
            fmt_bytes(freed)
        )
    } else {
        format!(
            "Tìm thấy {found} thư mục, tổng {} giải phóng được.",
            fmt_bytes(freed)
        )
    };
    if let Some(first) = errors.first() {
        s.push_str(&format!(" {} thư mục gốc lỗi. {first}", errors.len()));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::scan_status;

    #[test]
    fn stopped_scan_says_partial() {
        assert!(scan_status(3, 0, true, &[]).starts_with("Đã dừng: kết quả một phần"));
        assert!(scan_status(3, 0, false, &[]).starts_with("Tìm thấy 3"));
    }

    #[test]
    fn root_error_is_kept_after_scan_done() {
        let s = scan_status(0, 0, false, &["Lỗi X: denied".into()]);
        assert!(
            s.contains("1 thư mục gốc lỗi") && s.contains("Lỗi X: denied"),
            "{s}"
        );
    }
}
