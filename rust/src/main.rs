#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod jira;
mod model;

use eframe::Renderer;
use std::io::Write;
use std::sync::Mutex;

static LOG_LOCK: Mutex<()> = Mutex::new(());

/// 启动日志固定写到 %APPDATA%\my-jira-tasks\startup.log，便于在新机器上排查“双击没反应”。
fn log(msg: &str) {
    let _g = LOG_LOCK.lock();
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = std::path::PathBuf::from(appdata).join("my-jira-tasks");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("startup.log");
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = writeln!(
                f,
                "[{}] {}",
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
                msg
            );
        }
    }
}

fn show_error(msg: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            hwnd: *mut std::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            utype: u32,
        ) -> i32;
    }
    let text: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
    let cap: Vec<u16> = "我的任务".encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), cap.as_ptr(), 0x10);
    }
}

fn run_with(renderer: Renderer, cfg: model::JiraConfig) -> eframe::Result<()> {
    let name = match renderer {
        Renderer::Wgpu => "wgpu",
        Renderer::Glow => "glow",
    };
    log(&format!("init renderer={}", name));
    let options = eframe::NativeOptions {
        renderer,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 880.0])
            .with_min_inner_size([1080.0, 680.0])
            .with_title("我的任务"),
        ..Default::default()
    };
    let res = eframe::run_native(
        "我的任务",
        options,
        Box::new(move |cc| Box::new(app::App::new(cc, cfg))),
    );
    match &res {
        Ok(()) => log("run_native exited ok"),
        Err(e) => log(&format!("run_native error: {:?}", e)),
    }
    res
}

fn main() {
    log("---- start ----");
    log(&format!(
        "os={:?} arch={} exe={:?}",
        std::env::var("OS").unwrap_or_default(),
        std::env::consts::ARCH,
        std::env::current_exe().ok()
    ));

    std::panic::set_hook(Box::new(|info| {
        let msg = format!("程序异常：{}", info);
        log(&format!("PANIC {}", info));
        show_error(&msg);
    }));

    let cfg = model::load_config();
    log(&format!(
        "config loaded: base={} token_len={}",
        cfg.base_url,
        cfg.token.len()
    ));

    if let Err(e1) = run_with(Renderer::Wgpu, cfg.clone()) {
        log(&format!("wgpu 渲染失败，尝试 OpenGL 回退: {:?}", e1));
        if let Err(e2) = run_with(Renderer::Glow, cfg) {
            log(&format!("glow 回退也失败: {:?}", e2));
            show_error(&format!(
                "无法创建窗口渲染器。\n\nwgpu: {:?}\nOpenGL: {:?}\n\n日志：%APPDATA%\\my-jira-tasks\\startup.log",
                e1, e2
            ));
        }
    }
    log("---- exit ----");
}
