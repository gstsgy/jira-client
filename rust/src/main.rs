#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod jira;
mod model;

fn main() -> eframe::Result<()> {
    let cfg = model::load_config();
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 880.0])
            .with_min_inner_size([1080.0, 680.0])
            .with_title("我的任务"),
        ..Default::default()
    };
    eframe::run_native(
        "我的任务",
        options,
        Box::new(move |cc| Box::new(app::App::new(cc, cfg))),
    )
}
