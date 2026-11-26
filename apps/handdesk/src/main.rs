//! HandDesk Application Binary Entrypoint.

mod app;
mod config;
mod pipeline;
mod tray;
mod ui;

use app::HandDeskApp;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

fn main() -> anyhow::Result<()> {
    // Check for CLI diagnostic flags
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--list-cameras" || a == "-l") {
        use camera::{CameraBackend, NokhwaBackend};
        let backend = NokhwaBackend::new();
        println!("Scanning connected camera devices (Media Foundation)...");
        match backend.query_devices() {
            Ok(devices) => {
                if devices.is_empty() {
                    println!("No camera devices detected on system.");
                } else {
                    println!("Found {} camera device(s):", devices.len());
                    for dev in &devices {
                        println!("  [{}] {} ({})", dev.index, dev.name, dev.description);
                    }
                }
            }
            Err(e) => eprintln!("Error querying cameras: {e}"),
        }
        return Ok(());
    }

    // Initialize structured tracing logger
    tracing_subscriber::registry()
        .with(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,handdesk=debug,camera=debug,tracker=debug")),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Catch and log any panics instead of abrupt silent closing
    std::panic::set_hook(Box::new(|panic_info| {
        tracing::error!("Application panic occurred: {panic_info}");
        eprintln!("Application panic occurred: {panic_info}");
    }));

    tracing::info!("Launching HandDesk Phase 1...");

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 760.0])
            .with_min_inner_size([800.0, 540.0])
            .with_title("HandDesk - Live Hand Tracking Visualizer"),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native(
        "HandDesk",
        native_options,
        Box::new(|cc| Ok(Box::new(HandDeskApp::new(cc)))),
    )
    .map_err(|e| anyhow::anyhow!("Eframe application error: {e}"))?;

    tracing::info!("HandDesk exited cleanly");
    Ok(())
}
