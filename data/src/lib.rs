#[macro_use]
extern crate log;

#[macro_use]
pub mod localize;

pub mod app_graph;
pub mod config;
pub mod config_watcher;
pub mod dir_manager;
pub mod id;
pub mod node;
pub mod settings;
pub mod update;
pub mod utils;

use crate::{app_graph::AppGraph, config::Config, config_watcher::ConfigWatcher};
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
    pub config_watcher: ConfigWatcher,
}

impl<H: HardwareBridge> AppState<H> {
    pub fn set_config_saved(&mut self) {
        self.saved_config = Some(Config::from_app_graph(&self.app_graph));
    }

    /// Return true if the config changed on disk and was reloaded
    pub fn reload_config(&mut self) -> bool {
        let path = if self.dir_manager.settings().reload_config {
            self.dir_manager.current_config_path()
        } else {
            None
        };

        if !self.config_watcher.has_changed(path) {
            return false;
        }

        let Some(config) = self.dir_manager.get_config() else {
            return false;
        };

        let current_config = Config::from_app_graph(&self.app_graph);

        if config == current_config {
            self.saved_config = Some(current_config);
            return false;
        }

        if self.saved_config.as_ref() != Some(&current_config) {
            info!("config changed on disk, but not reloaded because of unsaved edits");
            return false;
        }

        self.update.set_valid_root_nodes_to_auto(
            &mut self.app_graph.nodes,
            &self.app_graph.root_nodes,
            &mut self.bridge,
        );
        self.app_graph.apply_config(config, self.bridge.hardware());
        self.set_config_saved();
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
