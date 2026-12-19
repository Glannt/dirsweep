//! SVG icons (Lucide, ISC) rasterized by egui_extras' resvg loader at the real pixel size.
//! Files live in `assets/icons/<name>.svg`; replace any of them keeping the name.

use eframe::egui;
use std::sync::OnceLock;

macro_rules! icons {
    ($($variant:ident => $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Icon { $($variant),* }

        const ALL: &[(Icon, &str, &[u8])] = &[
            $((Icon::$variant, $file, include_bytes!(concat!("../assets/icons/", $file, ".svg")))),*
        ];
    };
}

icons! {
    Folder => "folder",
    Sparkles => "sparkles",
    PackageSearch => "package-search",
    Plus => "plus",
    X => "x",
    Search => "search",
    Trash => "trash-2",
    Sliders => "sliders-horizontal",
    CheckAll => "check-check",
    Square => "square",
    Stop => "circle-stop",
    Warning => "triangle-alert",
    ChevronUp => "chevron-up",
    ChevronDown => "chevron-down",
    Refresh => "refresh-cw",
    FolderOpen => "folder-open",
    Eraser => "eraser",
    ExternalLink => "external-link",
    CircleCheck => "circle-check",
    CircleX => "circle-x",
    Link => "link",
    Cloud => "cloud",
    HardDrive => "hard-drive",
}

/// Lucide draws with `currentColor`, which resvg renders black. Make it white once, so
/// `tint` can recolor it to any theme color.
fn white_svgs() -> &'static [(&'static str, &'static [u8])] {
    static CACHE: OnceLock<Vec<(&'static str, &'static [u8])>> = OnceLock::new();
    CACHE.get_or_init(|| {
        ALL.iter()
            .map(|(_, name, bytes)| {
                let svg = String::from_utf8_lossy(bytes).replace("currentColor", "#ffffff");
                let leaked: &'static [u8] = Box::leak(svg.into_bytes().into_boxed_slice());
                (*name, leaked)
            })
            .collect()
    })
}

impl Icon {
    pub fn image(self, size: f32, tint: egui::Color32) -> egui::Image<'static> {
        let i = ALL
            .iter()
            .position(|(ic, _, _)| *ic == self)
            .expect("icon listed");
        let (name, bytes) = white_svgs()[i];
        egui::Image::from_bytes(format!("bytes://icon/{name}.svg"), bytes)
            .fit_to_exact_size(egui::vec2(size, size))
            .tint(tint)
    }
}

pub const SIZE: f32 = 16.0;

/// Icon in the current text color.
pub fn img(ui: &egui::Ui, icon: Icon) -> egui::Image<'static> {
    icon.image(SIZE, ui.visuals().text_color())
}

pub fn button(ui: &mut egui::Ui, icon: Icon, text: &str) -> egui::Response {
    ui.add(egui::Button::image_and_text(img(ui, icon), text))
}

pub fn button_enabled(ui: &mut egui::Ui, enabled: bool, icon: Icon, text: &str) -> egui::Response {
    let tint = if enabled {
        ui.visuals().text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    ui.add_enabled(
        enabled,
        egui::Button::image_and_text(icon.image(SIZE, tint), text),
    )
}

/// Icon-only button with a tooltip.
pub fn icon_button(ui: &mut egui::Ui, icon: Icon, tip: &str) -> egui::Response {
    ui.add(egui::Button::image(img(ui, icon)).frame(false))
        .on_hover_text(tip)
}

/// A small inline icon, e.g. before a label.
pub fn show(ui: &mut egui::Ui, icon: Icon, tint: egui::Color32) -> egui::Response {
    ui.add(icon.image(SIZE, tint))
}
