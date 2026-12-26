use std::path::PathBuf;

use data::dir_manager::DirManager;
use fslock::LockFile;

fn lock_dir(dir_manager: &DirManager) -> PathBuf {
    if cfg!(debug_assertions) {
        let _ = std::fs::create_dir_all("temp");
        PathBuf::from("temp")
    } else {
        dir_manager.cache_dir_path.clone()
    }
}

/// None if another window is already running
pub fn lock_window(dir_manager: &DirManager) -> Option<LockFile> {
    let lock_path = lock_dir(dir_manager).join("app.lock");
    let mut app_lock = LockFile::open(&lock_path).expect("Failed to open app lock file");
    if !app_lock.try_lock_with_pid().unwrap_or(false) {
        info!(
            "Another instance is already running. PID can be found in {:?}",
            lock_path
        );
        return None;
    }

    Some(app_lock)
}
