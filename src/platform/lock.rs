use std::fs::{self, File, OpenOptions, TryLockError};

use crate::engine::paths::{dependency_dir, lock_file};

pub enum LockAcquireError {
    AlreadyRunning,
    Io(std::io::Error),
}

pub struct SingleInstanceLock {
    _file: File,
}

impl SingleInstanceLock {
    pub fn acquire() -> Result<Self, LockAcquireError> {
        let dir = dependency_dir();
        if let Err(err) = fs::create_dir_all(&dir) {
            log::warn!("Gagal membuat folder engine untuk lock: {err}");
            return Err(LockAcquireError::Io(err));
        }

        let path = lock_file();
        let file = match OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&path)
        {
            Ok(f) => f,
            Err(err) => {
                log::warn!("Gagal membuka file lock {}: {err}", path.display());
                return Err(LockAcquireError::Io(err));
            }
        };

        match file.try_lock() {
            Ok(()) => Ok(Self { _file: file }),
            Err(TryLockError::WouldBlock) => Err(LockAcquireError::AlreadyRunning),
            Err(TryLockError::Error(err)) => {
                log::warn!("Gagal mengunci instance: {err}");
                Err(LockAcquireError::Io(err))
            }
        }
    }
}

impl Drop for SingleInstanceLock {
    fn drop(&mut self) {
        // Keep the 0-byte lockfile on disk to avoid the Unix unlink/recreate lock race.
        let _ = self._file.unlock();
    }
}

pub fn show_lock_warning(err: &LockAcquireError) {
    let description = match err {
        LockAcquireError::AlreadyRunning => {
            "Aplikasi FetchDrop sudah berjalan di latar belakang.".to_string()
        }
        LockAcquireError::Io(io_err) => {
            format!("Gagal mengakses berkas pengunci aplikasi: {io_err}")
        }
    };

    let _ = rfd::MessageDialog::new()
        .set_title("FetchDrop")
        .set_description(description)
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}
