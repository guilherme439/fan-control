use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use crate::args::Args;
use crate::integrated_test::init_test_logging;
use data::app_graph::AppGraph;
use data::config::Config;
use data::dir_manager::DirManager;
use data::{AppState, update::Update};
use hardware::{Hardware, HardwareBridge};

#[test]
fn test_config() {
    init_test_logging();

    let args = Args {
        config_dir_path: Some(PathBuf::from("./configs-examples")),
        config_name: Some("fake".into()),
        ..Default::default()
    };

    let dir_manager = DirManager::new(&args.config_dir_path, &args.config_name);

    let bridge = hardware::fake_hardware::FakeHardwareBridge::new().unwrap();

    let config = dir_manager.get_config().unwrap();

    let app_graph = AppGraph::from_config(config, bridge.hardware());

    let app_state = AppState {
        dir_manager,
        app_graph,
        update: Update::new(),
        bridge,
        saved_config: None,
        config_watcher: Default::default(),
        settings_watcher: Default::default(),
    };

    run(app_state)
}

#[test]
fn test_missing_hardware() {
    init_test_logging();

    let dir_manager = DirManager::new(
        &Some(PathBuf::from("./configs-examples")),
        &Some("fake".into()),
    );
    let config = dir_manager.get_config().unwrap();
    let bridge = hardware::fake_hardware::FakeHardwareBridge::new().unwrap();

    let is_control1_valid = |app_graph: &AppGraph| {
        app_graph
            .nodes
            .values()
            .find(|node| node.name() == "control1")
            .unwrap()
            .node_type
            .is_valid()
    };

    let mut app_graph = AppGraph::from_config(config.clone(), &Hardware::default());
    assert!(!is_control1_valid(&app_graph));
    assert_eq!(Config::from_app_graph(&app_graph), config);

    app_graph.update_hardware(bridge.hardware());
    assert!(is_control1_valid(&app_graph));
    assert_eq!(Config::from_app_graph(&app_graph), config);
}

fn run<H: HardwareBridge>(mut app_state: AppState<H>) {
    for _ in 0..20 {
        if let Err(e) = app_state.bridge.update() {
            error!("{e}");
            break;
        }

        app_state
            .update
            .optimized(
                &mut app_state.app_graph.nodes,
                &app_state.app_graph.root_nodes,
                &mut app_state.bridge,
                app_state.dir_manager.settings().inactive,
            )
            .unwrap();
        debug!("\n");
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn test_reload_config() {
    init_test_logging();

    let dir = std::env::temp_dir().join("fan-control-test-reload-config");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("test.toml");

    let replace_config = |content: &str| {
        fs::write(dir.join("tmp"), content).unwrap();
        fs::rename(dir.join("tmp"), &path).unwrap();
    };
    let flat = |value: u16| format!("[[Flat]]\nname = \"flat\"\nvalue = {value}\n");

    replace_config(&flat(10));

    let dir_manager = DirManager::new(&Some(dir.clone()), &Some("test".into()));
    let bridge = hardware::fake_hardware::FakeHardwareBridge::new().unwrap();
    let app_graph = AppGraph::from_config(dir_manager.get_config().unwrap(), bridge.hardware());

    let mut app_state = AppState {
        dir_manager,
        app_graph,
        update: Update::new(),
        bridge,
        saved_config: None,
        config_watcher: Default::default(),
        settings_watcher: Default::default(),
    };
    app_state.mark_config_as_saved();

    assert!(!reload(&mut app_state));

    replace_config(&flat(20));
    assert!(reload(&mut app_state));
    assert_eq!(flat_value(&mut app_state), &mut 20);

    replace_config("not a config");
    assert!(!reload(&mut app_state));

    // unsaved edits are kept
    *flat_value(&mut app_state) = 30;
    replace_config(&flat(40));
    assert!(!reload(&mut app_state));
    assert_eq!(flat_value(&mut app_state), &mut 30);

    // another config is selected in the settings file
    fs::write(dir.join("other.toml"), flat(50)).unwrap();
    fs::write(dir.join("settings.toml"), "current_config = \"other\"").unwrap();
    assert!(reload(&mut app_state));
    assert_eq!(flat_value(&mut app_state), &mut 50);
    assert!(app_state.dir_manager.config_names.contains("other"));

    fs::remove_dir_all(&dir).unwrap();
}

fn reload<H: HardwareBridge>(app_state: &mut AppState<H>) -> bool {
    (0..20).any(|_| {
        thread::sleep(Duration::from_millis(50));
        app_state.reload_config()
    })
}

fn flat_value<H: HardwareBridge>(app_state: &mut AppState<H>) -> &mut u16 {
    let node = app_state.app_graph.nodes.values_mut().next().unwrap();
    &mut node.node_type.unwrap_flat_mut().value
}
