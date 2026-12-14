use chrono::Local;
use log::{Level, LevelFilter, Log, Metadata, Record};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::engine::paths::{dependency_dir, log_file};

const MAX_BYTES: u64 = 256 * 1024;
const BACKUP_COUNT: usize = 2;

struct RotatingFileLogger {
    path: PathBuf,
    lock: Mutex<()>,
}

impl RotatingFileLogger {
    fn rotate_if_needed(&self) {
        let size = fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        if size < MAX_BYTES {
            return;
        }

        for idx in (1..=BACKUP_COUNT).rev() {
            let dst = PathBuf::from(format!("{}.{}", self.path.display(), idx));
            if idx == BACKUP_COUNT {
                let _ = fs::remove_file(&dst);
            }
            let src = if idx == 1 {
                self.path.clone()
            } else {
                PathBuf::from(format!("{}.{}", self.path.display(), idx - 1))
            };
            if src.exists() {
                let _ = fs::rename(&src, &dst);
            }
        }
    }
}

impl Log for RotatingFileLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= Level::Warn && metadata.target().starts_with("fetchdrop")
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let Ok(_guard) = self.lock.lock() else {
            return;
        };

        self.rotate_if_needed();

        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let ts = Local::now().format("%Y-%m-%d %H:%M:%S");
            let _ = writeln!(file, "{ts} [{}] {}", record.level(), record.args());
        }
    }

    fn flush(&self) {}
}

pub fn init_logging() {
    let dir = dependency_dir();
    let _ = fs::create_dir_all(&dir);
    let logger = Box::new(RotatingFileLogger {
        path: log_file(),
        lock: Mutex::new(()),
    });

    if log::set_boxed_logger(logger).is_ok() {
        log::set_max_level(LevelFilter::Warn);
    }
}
