#[macro_use]
extern crate log;

#[macro_use]
pub mod localize;

pub mod app_graph;
pub mod config;
pub mod dir_manager;
pub mod file_watcher;
pub mod id;
pub mod instance;
pub mod node;
pub mod settings;
pub mod update;
pub mod utils;

use crate::{app_graph::AppGraph, config::Config, file_watcher::FileWatcher};
use hardware::HardwareBridge;
use update::Update;

use crate::dir_manager::DirManager;

pub struct AppState<H: HardwareBridge> {
    pub dir_manager: DirManager,
    pub bridge: H,
    pub app_graph: AppGraph,
    pub update: Update,
    /// None if the config was loaded with unsaved edits
    pub saved_config: Option<Config>,
    pub config_watcher: FileWatcher,
    pub settings_watcher: FileWatcher,
}

impl<H: HardwareBridge> AppState<H> {
    pub fn mark_config_as_saved(&mut self) {
        self.saved_config = Some(Config::from_app_graph(&self.app_graph));
    }

    pub fn apply_saved_config(&mut self, config: Config) {
        self.update.set_valid_root_nodes_to_auto(
            &mut self.app_graph.nodes,
            &self.app_graph.root_nodes,
            &mut self.bridge,
        );
        self.app_graph.apply_config(config, self.bridge.hardware());
        self.mark_config_as_saved();
    }

    /// Return true if another config was selected in the settings file
    fn follow_selected_config(&mut self) -> bool {
        match self.dir_manager.change_config_from_settings_file() {
            Ok(Some(config)) => {
                self.apply_saved_config(config);
                info!("config changed from the settings file");
                true
            }
            Ok(None) => false,
            Err(e) => {
                warn!("can't change config from the settings file: {e}");
                false
            }
        }
    }

    /// Return true if the config changed on disk and was reloaded
    pub fn reload_config(&mut self) -> bool {
        let (config_path, settings_path) = if self.dir_manager.settings().reload_config {
            (
                self.dir_manager.current_config_path(),
                Some(self.dir_manager.settings_file_path()),
            )
        } else {
            (None, None)
        };

        if self.settings_watcher.has_changed(settings_path) && self.follow_selected_config() {
            return true;
        }

        if !self.config_watcher.has_changed(config_path) {
            return false;
        }

        let Some(new_config) = self.dir_manager.get_config() else {
            return false;
        };

        let running_config = Config::from_app_graph(&self.app_graph);

        if new_config == running_config {
            self.saved_config = Some(running_config);
            return false;
        }

        if self.saved_config.as_ref() != Some(&running_config) {
            info!("config changed on disk, but not reloaded because of unsaved edits");
            return false;
        }

        self.apply_saved_config(new_config);
        info!("config reloaded");
        true
    }
}

impl<H: HardwareBridge> AppState<H> {
    pub fn refresh_hardware(&mut self) {
        match self.bridge.refresh_hardware() {
            Ok(true) => {
                info!("New hardware found.");
                self.app_graph.update_hardware(self.bridge.hardware());
            }
            Ok(false) => {}
            Err(e) => error!("can't refresh hardware: {e}"),
        }
    }
}
