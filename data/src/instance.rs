use std::{
    fs,
    path::{Path, PathBuf},
};

use fslock::LockFile;

use crate::dir_manager::DirManager;

/// Ensure that only one instance of fan-control is running.
pub struct Instance {
    app_lock: LockFile,
    pub app_lock_path: PathBuf,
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
        }
    }

    /// Return false if another instance is already running.
    pub fn try_lock(&mut self) -> bool {
        self.app_lock.try_lock_with_pid().unwrap_or(false)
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
}
