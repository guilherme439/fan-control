use std::{
    fs,
    path::{Path, PathBuf},
};
#[cfg(feature = "ui")]
use std::{
    thread,
    time::{Duration, Instant},
};

use data::dir_manager::DirManager;
use fslock::LockFile;

/// Ensure that only one instance controls the fans.
pub struct Instance {
    #[cfg(feature = "ui")]
    app_lock_path: PathBuf,
    #[cfg(feature = "ui")]
    app_lock: LockFile,
    /// Held by the instance that controls the fans, with or without a window.
    fans_lock: LockFile,
    /// Created by the window to ask `--cli` to quit.
    quit_request_path: PathBuf,
}

impl Instance {
    pub fn new(dir_manager: &DirManager) -> Self {
        if cfg!(debug_assertions) {
            let _ = fs::create_dir_all("temp");
            Self::in_dir(Path::new("temp"))
        } else {
            Self::in_dir(&dir_manager.cache_dir_path)
        }
    }

    fn in_dir(dir: &Path) -> Self {
        let open = |path: &Path| LockFile::open(path).expect("Failed to open app lock file");

        #[cfg(feature = "ui")]
        let app_lock_path = dir.join("app.lock");

        Self {
            #[cfg(feature = "ui")]
            app_lock: open(&app_lock_path),
            #[cfg(feature = "ui")]
            app_lock_path,
            fans_lock: open(&dir.join("fans.lock")),
            quit_request_path: dir.join("quit_cli"),
        }
    }

    pub fn lock_cli(&mut self) -> bool {
        if !self.fans_lock.try_lock().unwrap_or(false) {
            error!("fan-control is already running");
            return false;
        }

        let _ = fs::remove_file(&self.quit_request_path);
        true
    }

    pub fn is_quit_requested(&self) -> bool {
        self.quit_request_path.exists()
    }

    #[cfg(feature = "ui")]
    pub fn lock_window(&mut self, update_delay: u64) -> bool {
        if !self.app_lock.try_lock_with_pid().unwrap_or(false) {
            info!(
                "Another instance is already running. PID can be found in {:?}",
                self.app_lock_path
            );
            return false;
        }

        // `--cli` looks for the request once per update
        let timeout = Duration::from_millis(update_delay) + Duration::from_secs(10);
        let start = Instant::now();

        while !self.fans_lock.try_lock().unwrap_or(false) {
            if start.elapsed() > timeout {
                error!("--cli is still running, and did not quit when asked");
                return false;
            }

            // asked each time, because `--cli` removes old requests when it starts
            if let Err(e) = fs::write(&self.quit_request_path, "") {
                error!("can't ask --cli to quit: {e}");
            }
            thread::sleep(Duration::from_millis(100));
        }

        let _ = fs::remove_file(&self.quit_request_path);
        true
    }
}

#[cfg(all(test, feature = "ui"))]
mod test {
    use super::*;

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fan-control-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn cli_does_not_start_with_a_window_open() {
        let dir = test_dir("window-open");
        let mut window = Instance::in_dir(&dir);
        assert!(window.lock_window(0));

        assert!(!Instance::in_dir(&dir).lock_cli());
        assert!(!Instance::in_dir(&dir).lock_window(0));

        drop(window);
        assert!(Instance::in_dir(&dir).lock_cli());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn window_makes_cli_quit() {
        let dir = test_dir("cli-running");
        fs::write(dir.join("quit_cli"), "").unwrap();

        let mut cli = Instance::in_dir(&dir);
        assert!(cli.lock_cli());
        assert!(!cli.is_quit_requested());

        let cli_thread = thread::spawn(move || {
            while !cli.is_quit_requested() {
                thread::sleep(Duration::from_millis(10));
            }
        });

        let mut window = Instance::in_dir(&dir);
        assert!(window.lock_window(0));
        assert!(!window.is_quit_requested());

        cli_thread.join().unwrap();
        drop(window);
        fs::remove_dir_all(dir).unwrap();
    }
}
