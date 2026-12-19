use std::fs::{self, OpenOptions};
use std::path::Path;
use std::sync::Mutex;

const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;

pub fn init(logs_dir: &Path, level: &str) {
    if fs::create_dir_all(logs_dir).is_err() {
        return;
    }
    let log_path = logs_dir.join("dualsave.log");
    if let Ok(meta) = fs::metadata(&log_path) {
        if meta.len() > MAX_LOG_BYTES {
            let _ = fs::rename(&log_path, logs_dir.join("dualsave.old.log"));
        }
    }
    let Ok(file) = OpenOptions::new().create(true).append(true).open(&log_path) else {
        return;
    };
    let level = level
        .parse::<tracing::Level>()
        .unwrap_or(tracing::Level::INFO);
    let _ = tracing_subscriber::fmt()
        .with_max_level(level)
        .with_ansi(false)
        .with_writer(Mutex::new(file))
        .try_init();
}
