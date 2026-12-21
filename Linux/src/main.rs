//! ECHO for Linux: egui, GStreamer and libsecret.
//! The UI lives in `ui/`; this file is the entry point: GStreamer init, window, and the app loop.

mod api;
mod model;
mod mpris;
mod secrets;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    gst::init().expect("GStreamer could not start");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ECHO")
            .with_inner_size([1040.0, 720.0])
            .with_min_inner_size([760.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native("ECHO", options, Box::new(|cc| Ok(Box::new(ui::app::App::new(cc)))))
}
