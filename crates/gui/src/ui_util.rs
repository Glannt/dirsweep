use dirsweep_core::util::{command, plain_path};
use eframe::egui;
use std::path::Path;

/// Opens Explorer with `path` selected.
pub fn reveal(path: &Path) {
    let arg = format!("/select,{}", plain_path(path).display());
    let _ = command("explorer").arg(arg).spawn();
}

/// A path label with a right-click menu: reveal in Explorer, copy path.
pub fn path_label(ui: &mut egui::Ui, shown: &str, full: &Path) {
    let resp = ui.add(
        egui::Label::new(shown)
            .truncate()
            .sense(egui::Sense::click()),
    );
    let resp = resp.on_hover_text(plain_path(full).display().to_string());
    if resp.double_clicked() {
        reveal(full);
    }
    resp.context_menu(|ui| {
        if ui.button("Mở trong Explorer").clicked() {
            reveal(full);
            ui.close();
        }
        if ui.button("Copy đường dẫn").clicked() {
            ui.ctx().copy_text(plain_path(full).display().to_string());
            ui.close();
        }
    });
}
