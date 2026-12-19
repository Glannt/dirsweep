//! Empty eframe window with the same features as dirsweep-gui: the RAM floor that
//! docs/engineering/PERFORMANCE.md compares against. `cargo run --release --example floor`
fn main() -> eframe::Result {
    eframe::run_ui_native("floor", eframe::NativeOptions::default(), |ui, _| {
        ui.label("floor");
    })
}
