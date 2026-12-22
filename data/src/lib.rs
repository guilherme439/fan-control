#[macro_use]
extern crate log;

#[macro_use]
pub mod localize;

pub mod app_graph;
pub mod config;
pub mod dir_manager;
pub mod id;
pub mod node;
pub mod settings;
pub mod update;
pub mod utils;

use crate::app_graph::AppGraph;
use hardware::HardwareBridge;
use update::Update;

use crate::dir_manager::DirManager;

pub struct AppState<H: HardwareBridge> {
    pub dir_manager: DirManager,
    pub bridge: H,
    pub app_graph: AppGraph,
    pub update: Update,
}

impl<H: HardwareBridge> AppState<H> {
    /// Use the hardware found after the start, if there is any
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
