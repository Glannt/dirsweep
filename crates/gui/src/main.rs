#![windows_subsystem = "windows"]
//! dirsweep GUI: Project / System / Leftovers / Disk usage tabs over dirsweep-core.

mod disk_tab;
mod icons;
mod leftovers_tab;
mod project_tab;
mod system_tab;
mod ui_util;

use eframe::egui;
use icons::Icon;

#[derive(PartialEq, Eq, Clone, Copy)]
enum Tab {
    Project,
    System,
    Leftovers,
    Disk,
}

struct App {
    tab: Tab,
    project: project_tab::ProjectTab,
    system: system_tab::SystemTab,
    leftovers: leftovers_tab::LeftoversTab,
    disk: disk_tab::DiskTab,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("tabs").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (tab, icon, label) in [
                    (Tab::Project, Icon::Folder, "Project"),
                    (Tab::System, Icon::Sparkles, "Hệ thống"),
                    (Tab::Leftovers, Icon::PackageSearch, "App sót lại"),
                    (Tab::Disk, Icon::HardDrive, "Dung lượng ổ"),
                ] {
                    let selected = self.tab == tab;
                    let img = icons::img(ui, icon);
                    if ui
                        .add(egui::Button::selectable(selected, (img, label)))
                        .clicked()
                    {
                        self.tab = tab;
                    }
                }
            });
            ui.add_space(2.0);
        });
        egui::CentralPanel::default_margins().show(ui, |ui| match self.tab {
            Tab::Project => self.project.ui(ui),
            Tab::System => self.system.ui(ui),
            Tab::Leftovers => self.leftovers.ui(ui),
            Tab::Disk => self.disk.ui(ui),
        });
        // Workers deliver events between frames; keep draining them in every tab.
        self.project.poll(ui.ctx());
        self.system.poll();
        self.leftovers.poll();
        self.disk.poll();
    }
}

/// Segoe UI covers Vietnamese diacritics; fall back to egui's fonts if it is missing.
fn setup_fonts(ctx: &egui::Context) {
    let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "segoe".into(),
        std::sync::Arc::new(egui::FontData::from_owned(bytes)),
    );
    if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        family.insert(0, "segoe".into());
    }
    ctx.set_fonts(fonts);
}

/// Also the folder name under %APPDATA% where window state is stored.
const APP_ID: &str = "dirsweep";

fn main() -> eframe::Result {
    // eframe saves size, position and maximized state on close (persistence feature) and
    // restores them, clamped to the monitors. `centered` would override the saved position,
    // so only center when nothing is saved yet.
    let saved = eframe::storage_dir(APP_ID).is_some_and(|d| d.join("app.ron").exists());
    let options = eframe::NativeOptions {
        centered: !saved,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 760.0])
            .with_min_inner_size([720.0, 480.0])
            .with_title("dirsweep"),
        ..Default::default()
    };
    eframe::run_native(
        APP_ID,
        options,
        Box::new(|cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            setup_fonts(&cc.egui_ctx);
            Ok(Box::new(App {
                tab: Tab::Project,
                project: project_tab::ProjectTab::default(),
                system: system_tab::SystemTab::new(cc.egui_ctx.clone()),
                leftovers: leftovers_tab::LeftoversTab::new(cc.egui_ctx.clone()),
                disk: disk_tab::DiskTab::new(cc.egui_ctx.clone()),
            }))
        }),
    )
}
