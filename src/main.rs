//! OxyConvert desktop application entry point.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use clap::Parser;
use oxyconvert::cli::{Cli, Commands, run_cli};
use oxyconvert::ui::OxyConvertApp;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let cli = Cli::parse();

    let initial_file = match &cli.command {
        None | Some(Commands::Gui) => None,
        Some(Commands::Open { input }) => Some(input.clone()),
        _ => return run_cli(cli),
    };

    // Launch egui GUI application
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1150.0, 740.0])
            .with_min_inner_size([800.0, 520.0])
            .with_title("OxyConvert"),
        ..Default::default()
    };

    eframe::run_native(
        "OxyConvert",
        native_options,
        Box::new(move |cc| {
            let mut app = OxyConvertApp::new(cc);
            if let Some(path) = initial_file {
                app.load_file(path);
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| format!("Failed to launch GUI: {e}").into())
}
