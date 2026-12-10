// console 子系统会让 Windows 在 GUI 旁边多开一个黑窗口；测试二进制还要读 stdout，所以只关正式产物。
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod app;
mod app_menu;
mod autostart;
mod clipboard;
mod dock;
mod drag_out;
mod gpu;
#[cfg(target_os = "macos")]
mod gpui_card;
#[cfg(target_os = "macos")]
mod gpui_protocol;
mod icon_paths;
mod icons;
mod jobs;
#[cfg(target_os = "macos")]
mod liquid_glass;
mod meminfo;
mod overlay;
mod paths;
mod preview;
mod record;
#[cfg(not(target_os = "macos"))]
mod record_portable;
mod screenshot;
mod settings;
mod startup;
mod store;
mod text_tools;
mod theme;
mod transfer;
mod translate;
mod tray;
mod update;
mod win_caption;
mod window_style;

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread;

use app::ClipSyncApp;
use clipsync_core::engine;
use clipsync_core::lan::LanConfig;
use clipsync_core::mqtt::BrokerLinks;
use settings::{Preferences, Settings, ThemeMode};
use store::History;

const SINGLE_INSTANCE_PORT: u16 = 48124;

#[derive(Clone, Copy)]
enum InstanceRequest {
    Show,
    #[cfg(target_os = "macos")]
    GpuiCard,
}

impl InstanceRequest {
    fn from_args() -> Self {
        #[cfg(target_os = "macos")]
        if std::env::args_os().any(|arg| arg == "--gpui-card") {
            return Self::GpuiCard;
        }
        Self::Show
    }

    fn from_byte(byte: u8) -> Self {
        #[cfg(target_os = "macos")]
        if byte == 2 {
            return Self::GpuiCard;
        }
        let _ = byte;
        Self::Show
    }

    fn to_byte(self) -> u8 {
        match self {
            Self::Show => 1,
            #[cfg(target_os = "macos")]
            Self::GpuiCard => 2,
        }
    }
}

fn main() -> eframe::Result {
    gpu::disable_error_dialogs();
    if gpu::guard() {
        return Ok(());
    }
    startup::begin();
    startup::install_panic_hook();
    if gpu::using_fallback() {
        startup::note("渲染进程曾因 Vulkan 驱动崩溃退出，本次使用 DX12");
    }

    let listener = match TcpListener::bind(("127.0.0.1", SINGLE_INSTANCE_PORT)) {
        Ok(listener) => Some(listener),
        Err(error) => {
            if error.kind() == std::io::ErrorKind::AddrInUse && notify_existing_instance(InstanceRequest::from_args()) {
                startup::note("已有实例在运行，这次启动只负责唤醒它");
                return Ok(());
            }
            startup::note(&format!(
                "单实例端口 {SINGLE_INSTANCE_PORT} 不可用（{error}），这次照常启动"
            ));
            None
        }
    };
    let (show_tx, show_rx) = mpsc::channel();
    if let Some(listener) = listener {
        start_instance_server(listener, show_tx);
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        // 异步这边只有 broker 连接和文件收发，默认按逻辑核数开 worker 白占栈。
        .worker_threads(2)
        .build()
        .expect("tokio runtime");
    let _guard = runtime.enter();
    let engine = engine::spawn_with_lan(BrokerLinks, Some(LanConfig::default()));
    let history = History::open(paths::app_dir().join("history.json"));
    let settings = Settings::open(paths::app_dir().join("settings.json"), &paths::install_id());
    let preferences = Preferences::open(paths::app_dir().join("preferences.json"));

    let result = eframe::run_native(
        "ClipSyncRust",
        native_options(),
        Box::new(move |ctx| {
            let dark = configure_shell(&ctx.egui_ctx, preferences.theme());
            // Windows 那条原生标题条得跟着主题色走，放在主题定下来之后。
            win_caption::tint(dark);
            // Dock 点击：给 winit 的 ApplicationDelegate 补 reopen，窗口藏着时能抬起来。
            dock::install(ctx.egui_ctx.clone());
            let tray = tray::Tray::try_install(ctx.egui_ctx.clone());
            let app = ClipSyncApp::new(
                engine,
                history,
                settings,
                preferences,
                screenshot::Hotkeys::new(&ctx.egui_ctx),
                show_rx,
                tray,
            );
            #[cfg(target_os = "macos")]
            let app = app.with_liquid_glass(ctx);
            startup::mark_running();
            Ok(Box::new(app))
        }),
    );
    if let Err(error) = &result {
        if gpu::can_retry() {
            startup::note(&format!("窗口创建失败，尝试切换 DX12：{error}"));
            std::process::exit(gpu::RENDER_FAILED);
        }
        startup::fail(&format!(
            "窗口创建失败 / Failed to create window：{error}\n请升级显卡驱动 / Update the graphics driver"
        ));
    }
    result
}

fn configure_shell(ctx: &egui::Context, mode: ThemeMode) -> bool {
    theme::configure(ctx);
    let dark = theme::apply(ctx, mode);
    icons::install(ctx);
    dark
}

fn native_options() -> eframe::NativeOptions {
    let viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size(window_style::WINDOW_SIZE)
        .with_min_inner_size(window_style::WINDOW_MIN_SIZE)
        .with_fullsize_content_view(true)
        .with_titlebar_shown(false)
        .with_title_shown(false)
        .with_icon(icons::app_icon());
    #[cfg(target_os = "macos")]
    let viewport = viewport.with_transparent(liquid_glass::available());

    eframe::NativeOptions {
        viewport,
        ..Default::default()
    }
}

fn start_instance_server(listener: TcpListener, show_tx: mpsc::Sender<InstanceRequest>) {
    thread::Builder::new()
        .name("clipsync-instance".into())
        .spawn(move || {
            listener.set_nonblocking(false).ok();
            while let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 1];
                let _ = stream.read(&mut buf);
                let _ = show_tx.send(InstanceRequest::from_byte(buf[0]));
            }
        })
        .ok();
}

fn notify_existing_instance(request: InstanceRequest) -> bool {
    match TcpStream::connect(("127.0.0.1", SINGLE_INSTANCE_PORT)) {
        Ok(mut stream) => stream.write_all(&[request.to_byte()]).is_ok(),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A panic here kills the process outright: the startup closure runs inside winit's
    // `extern "C"` launch callback, so it aborts with an empty faulting stack.
    #[test]
    fn startup_style_renders_both_themes() {
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let ctx = egui::Context::default();
            configure_shell(&ctx, mode);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.label("Aa09 中文");
                theme::frost(
                    ui.ctx(),
                    ui.max_rect(),
                    theme::GLASS_RADIUS,
                    theme::frost_layer(),
                );
            });
            output.textures_delta.clear();
        }
    }
}
