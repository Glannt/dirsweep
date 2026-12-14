#![windows_subsystem = "windows"]
//! dirsweep GUI: Project / System / Leftovers tabs over dirsweep-core.

mod leftovers_tab;
mod project_tab;
mod system_tab;
mod ui_util;

use eframe::egui;

#[derive(PartialEq, Eq, Clone, Copy)]
enum Tab {
    Project,
    System,
    Leftovers,
}

struct App {
    tab: Tab,
    project: project_tab::ProjectTab,
    system: system_tab::SystemTab,
    leftovers: leftovers_tab::LeftoversTab,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Project, "📁 Project");
                ui.selectable_value(&mut self.tab, Tab::System, "🧹 Hệ thống");
                ui.selectable_value(&mut self.tab, Tab::Leftovers, "🔎 App sót lại");
            });
        });
        egui::CentralPanel::default_margins().show(ui, |ui| match self.tab {
            Tab::Project => self.project.ui(ui),
            Tab::System => self.system.ui(ui),
            Tab::Leftovers => self.leftovers.ui(ui),
        });
        // Workers deliver events between frames; keep draining them in every tab.
        self.project.poll(ui.ctx());
        self.system.poll();
        self.leftovers.poll();
    }
}

/// Segoe UI covers Vietnamese diacritics; fall back to egui's fonts if it is missing.
fn setup_fonts(ctx: &egui::Context) {
    let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") else { return };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("segoe".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
    if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        family.insert(0, "segoe".into());
    }
    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 760.0]).with_title("dirsweep"),
        ..Default::default()
    };
    eframe::run_native(
        "dirsweep",
        options,
        Box::new(|cc| {
            setup_fonts(&cc.egui_ctx);
            Ok(Box::new(App {
                tab: Tab::Project,
                project: project_tab::ProjectTab::default(),
                system: system_tab::SystemTab::new(cc.egui_ctx.clone()),
                leftovers: leftovers_tab::LeftoversTab::new(cc.egui_ctx.clone()),
            }))
        }),
    )
}
