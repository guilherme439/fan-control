// to not launch a console on Windows, only in release
// because it blocks all logs, from C# AND Rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{env, fs};

use args::Args;
use clap::Parser;
#[cfg(feature = "ui")]
use cli::CliExit;
use data::{
    AppState, app_graph::AppGraph, dir_manager::DirManager, instance::Instance, update::Update,
};
use hardware::{self, HardwareBridge};
use log::LevelFilter;
use thiserror::Error;

#[allow(unused_imports)]
#[macro_use]
extern crate log;

pub mod args;
mod cli;

#[cfg(all(test, feature = "fake_hardware"))]
mod fake_integrated_test;

#[cfg(test)]
mod integrated_test;

#[derive(Error, Debug)]
pub enum Error {
    #[error(transparent)]
    Hardware(#[from] hardware::HardwareError),
}

pub type Result<T> = std::result::Result<T, Error>;

fn setup_logs(args: &Args, dir_manager: &DirManager, keep_previous_logs: bool) {
    let mut builder = env_logger::builder();

    fn filter_workspace_crates(
        builder: &mut env_logger::Builder,
        level_filter: LevelFilter,
    ) -> &mut env_logger::Builder {
        // allow other crate to show warn level of error
        builder.filter_level(LevelFilter::Warn);
        builder.filter_module("hardware", level_filter);
        builder.filter_module("data", level_filter);
        #[cfg(feature = "ui")]
        builder.filter_module("ui", level_filter);
        builder.filter_module("fan_control", level_filter);
        builder
    }

    if args.info {
        filter_workspace_crates(&mut builder, LevelFilter::Info);
    };

    if args.debug {
        filter_workspace_crates(&mut builder, LevelFilter::Debug);
    };

    let log_file = if let Some(log_file_path) = &args.log_file {
        Some(log_file_path.clone())
    } else if cfg!(target_os = "windows") {
        Some(dir_manager.cache_dir_path.join("log.txt"))
    } else {
        None
    };

    if let Some(log_file_path) = &log_file {
        unsafe {
            env::set_var("FAN_CONTROL_LOG_FILE", log_file_path);
        }
        if !keep_previous_logs && let Err(e) = fs::write(log_file_path, "") {
            warn!("can't clear the content of log file: {e}");
        }

        match fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_file_path)
        {
            Ok(log_file) => {
                let pipe = env_logger::Target::Pipe(Box::new(log_file));
                builder.target(pipe);
            }
            Err(e) => {
                error!("can't create/open log file: {e}");
            }
        };
    }

    if log_file.is_some() {
        builder.format_timestamp_secs();
    } else {
        builder.format_timestamp(None);
    }
    builder.init();
}

fn try_run() -> Result<()> {
    let args = Args::parse();

    let dir_manager = DirManager::new(&args.config_dir_path, &args.config_name);

    let mut instance = Instance::new(&dir_manager);
    let already_running = !instance.try_lock();

    // the instance that is running may be using the same log file
    setup_logs(&args, &dir_manager, already_running);

    #[cfg(feature = "ui")]
    ui::localize::localize();
    data::localize::localize();

    // checked before using the hardware, because on Linux the fans are set to auto on exit
    if already_running && !args.serialize_hardware {
        #[cfg(feature = "ui")]
        if !args.cli {
            info!("fan-control is already running, asking it to show its window");
            instance.request_window();
            return Ok(());
        }

        error!("fan-control is already running");
        return Ok(());
    }

    let bridge = hardware::new()?;
    let hardware = bridge.hardware();

    debug!("sensors found: {hardware:?}");

    if args.serialize_hardware {
        dir_manager.serialize_hardware(hardware);
        return Ok(());
    }

    let cached_config = dir_manager.get_config_cached();
    let has_unsaved_edits = cached_config.is_some();

    let app_graph = match cached_config.or_else(|| dir_manager.get_config()) {
        Some(config) => AppGraph::from_config(config, hardware),
        None => AppGraph::default(hardware),
    };

    let mut app_state = AppState {
        dir_manager,
        bridge,
        app_graph,
        update: Update::new(),
        saved_config: None,
        config_watcher: Default::default(),
        settings_watcher: Default::default(),
    };

    if !has_unsaved_edits {
        app_state.mark_config_as_saved();
    }

    #[cfg(not(feature = "ui"))]
    cli::run_cli(&mut app_state, &instance);
    #[cfg(feature = "ui")]
    {
        if !args.cli {
            let start_minimized = app_state.dir_manager.settings().start_minimized;
            ui::run_ui(app_state, instance, start_minimized);
        } else if let CliExit::OpenWindow = cli::run_cli(&mut app_state, &instance) {
            ui::run_ui(app_state, instance, false);
        }
    }

    Ok(())
}

fn main() {
    if let Err(e) = try_run() {
        error!("{e}");
    }
}
