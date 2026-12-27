use std::{
    fs, io,
    path::{Path, PathBuf},
};

use fslock::LockFile;

use crate::dir_manager::DirManager;

/// Ensure that only one instance of fan-control is running.
pub struct Instance {
    app_lock: LockFile,
    pub app_lock_path: PathBuf,
    /// Created by a new instance, to ask the one that is running to show its window.
    window_open_path: PathBuf,
}

impl Instance {
    pub fn new(dir_manager: &DirManager) -> Self {
        if cfg!(debug_assertions) {
            let temp_dir = PathBuf::from("temp");
            let _ = fs::create_dir_all(&temp_dir);
            Self::in_dir(&temp_dir)
        } else {
            Self::in_dir(&dir_manager.cache_dir_path)
        }
    }

    fn in_dir(dir: &Path) -> Self {
        let app_lock_path = dir.join("app.lock");

        Self {
            app_lock: LockFile::open(&app_lock_path).expect("Failed to open app lock file"),
            app_lock_path,
            window_open_path: dir.join("window.open"),
        }
    }

    /// Return false if another instance is already running.
    pub fn try_lock(&mut self) -> bool {
        let locked = self.app_lock.try_lock_with_pid().unwrap_or(false);

        if locked {
            // left by an instance that crashed
            self.take_window_request();
        }

        locked
    }

    /// Ask the running instance to show its window.
    pub fn request_window(&self) -> io::Result<()> {
        fs::write(&self.window_open_path, "")
    }

    /// Return true once for each request.
    pub fn take_window_request(&self) -> bool {
        fs::remove_file(&self.window_open_path).is_ok()
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn test_dir(name: &str) -> PathBuf {
        let dir = Path::new("./.test/instance").join(name);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn only_one_instance_runs() {
        let dir = test_dir("only-one-instance");

        let mut first = Instance::in_dir(&dir);
        let mut second = Instance::in_dir(&dir);
        assert!(first.try_lock());
        assert!(!second.try_lock());

        drop(first);
        assert!(second.try_lock());
    }

    #[test]
    fn window_is_requested_once() {
        let dir = test_dir("window-request");

        let mut running = Instance::in_dir(&dir);
        assert!(running.try_lock());
        assert!(!running.take_window_request());

        Instance::in_dir(&dir).request_window().unwrap();
        assert!(running.take_window_request());
        assert!(!running.take_window_request());
    }

    #[test]
    fn old_window_request_is_ignored() {
        let dir = test_dir("old-window-request");

        let mut instance = Instance::in_dir(&dir);
        instance.request_window().unwrap();
        assert!(instance.try_lock());
        assert!(!instance.take_window_request());
    }
}
