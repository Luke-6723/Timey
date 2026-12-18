#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::Path;

use chrono::Utc;
use eframe::egui;
use timey::{
    storage::{Storage, StorageError},
    tracker::Tracker,
    ui::TimeyApp,
};

struct Startup {
    tracker: Tracker,
    storage: Storage,
    notice: Option<String>,
}

fn main() -> eframe::Result {
    let startup = match load_startup() {
        Ok(startup) => startup,
        Err(error) => exit_with_error(&error.to_string()),
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Timey")
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([380.0, 560.0]),
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "Timey",
        options,
        Box::new(move |creation_context| {
            let app = TimeyApp::new(
                &creation_context.egui_ctx,
                startup.tracker,
                startup.storage,
                startup.notice,
            );
            Ok(Box::new(app))
        }),
    )
}

fn load_startup() -> Result<Startup, StorageError> {
    let storage = Storage::in_user_data_dir()?;
    let loaded = storage.load(Utc::now())?;
    let notice = loaded
        .corrupt_backup
        .map(|backup_path| corrupt_data_notice(&backup_path));

    Ok(Startup {
        tracker: Tracker::new(loaded.data),
        storage,
        notice,
    })
}

fn corrupt_data_notice(backup_path: &Path) -> String {
    format!(
        "Saved data could not be read, so Timey started fresh. The old file was kept at {}",
        backup_path.display()
    )
}

fn exit_with_error(message: &str) -> ! {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Timey could not start")
        .set_description(message)
        .show();

    std::process::exit(1);
}
