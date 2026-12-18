#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod jira;
mod model;

use eframe::Renderer;
use std::io::Write;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static LOG_LOCK: Mutex<()> = Mutex::new(());

/// 启动日志固定写到 %APPDATA%\my-jira-tasks\startup.log，便于排查“双击没反应”。
pub(crate) fn log(msg: &str) {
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

fn state_dir() -> std::path::PathBuf {
    match std::env::var("APPDATA") {
        Ok(appdata) => std::path::PathBuf::from(appdata).join("my-jira-tasks"),
        Err(_) => std::path::PathBuf::from("."),
    }
}

/// 子进程：真正创建窗口并运行界面。渲染器由父进程通过参数指定。
fn child_main(renderer_name: &str) {
    let renderer = if renderer_name == "glow" {
        Renderer::Glow
    } else {
        Renderer::Wgpu
    };
    log(&format!(
        "child start renderer={} pid={} ready_file={:?}",
        renderer_name,
        std::process::id(),
        std::env::var("MYTASKS_READY_FILE").ok()
    ));

    std::panic::set_hook(Box::new(|info| {
        log(&format!("PANIC {}", info));
        show_error(&format!("程序异常：{}", info));
    }));

    let cfg = model::load_config();
    log(&format!(
        "config loaded: base={} token_len={}",
        cfg.base_url,
        cfg.token.len()
    ));

    log(&format!("init renderer={}", renderer_name));
    let options = eframe::NativeOptions {
        renderer,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 880.0])
            .with_min_inner_size([1080.0, 680.0])
            .with_title("我的任务"),
        ..Default::default()
    };
    match eframe::run_native(
        "我的任务",
        options,
        Box::new(move |cc| Box::new(app::App::new(cc, cfg))),
    ) {
        Ok(()) => log(&format!("renderer {} exited ok", renderer_name)),
        Err(e) => log(&format!("renderer {} error: {:?}", renderer_name, e)),
    }
}

const RENDERER_ORDER: [&str; 2] = ["wgpu", "glow"];

/// 父进程：作为守护/选择进程，依次用子进程尝试 wgpu、OpenGL，直到某次成功画出前两帧。
/// 这样即便某个渲染器直接崩溃、卡死或静默退出，也能自动换下一个，并留下日志。
fn parent_main() {
    log("==== app launch ====");
    log(&format!(
        "os={:?} arch={} pid={}",
        std::env::var("OS").unwrap_or_default(),
        std::env::consts::ARCH,
        std::process::id()
    ));

    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            log(&format!("current_exe failed: {}", e));
            show_error("无法定位自身路径。");
            return;
        }
    };
    let dir = state_dir();
    let _ = std::fs::create_dir_all(&dir);
    let memo_path = dir.join("renderer.txt");

    // 优先使用上次成功的渲染器；没有记录时先试 wgpu（DX12）
    let remembered = std::fs::read_to_string(&memo_path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| RENDERER_ORDER.contains(&s.as_str()));
    let mut order: Vec<&str> = Vec::new();
    if let Some(r) = &remembered {
        order.push(if r == "glow" { "glow" } else { "wgpu" });
    }
    for r in RENDERER_ORDER {
        if !order.contains(&r) {
            order.push(r);
        }
    }
    log(&format!("renderer order: {:?}", order));

    for (idx, renderer) in order.iter().enumerate() {
        let ready = dir.join(format!("ready-{}-{}.tmp", std::process::id(), renderer));
        let _ = std::fs::remove_file(&ready);
        log(&format!("spawn child[{}] renderer={}", idx, renderer));

        let mut cmd = std::process::Command::new(&exe);
        cmd.arg("--child")
            .arg(renderer)
            .env("MYTASKS_READY_FILE", &ready);
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                log(&format!("spawn failed: {}", e));
                continue;
            }
        };

        let deadline = Instant::now() + Duration::from_secs(12);
        let mut ready_ok = false;
        let mut early_exit: Option<std::process::ExitStatus> = None;
        loop {
            if ready.exists() {
                ready_ok = true;
                break;
            }
            match child.try_wait() {
                Ok(Some(st)) => {
                    early_exit = Some(st);
                    break;
                }
                Ok(None) => {}
                Err(_) => break,
            }
            if Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }

        if ready_ok {
            let _ = std::fs::remove_file(&ready);
            let _ = std::fs::write(&memo_path, renderer);
            log(&format!("renderer {} ready (pid={})", renderer, child.id()));
            let status = child.wait();
            log(&format!("child exited: {:?}", status));
            log("---- app exit ----");
            return;
        }

        let _ = std::fs::remove_file(&ready);
        match early_exit {
            Some(st) => log(&format!("renderer {} exited early: {:?}", renderer, st)),
            None => {
                log(&format!("renderer {} not ready in 12s, killing", renderer));
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    log("all renderers failed");
    show_error("无法启动界面：wgpu(DX12) 与 OpenGL 两种渲染方式都失败或被阻塞。\n\n请把日志发给开发者：\n%APPDATA%\\my-jira-tasks\\startup.log");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--child") {
        let name = args.get(pos + 1).map(String::as_str).unwrap_or("wgpu");
        child_main(name);
    } else {
        parent_main();
    }
}
