use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use bullastrator_cli::config::{
    DEFAULT_THEME, default_encryption_key_path_for, load_config, resolve_theme_color,
};

#[test]
fn key_path_lives_next_to_config_file() {
    let cfg = Path::new("/etc/bullastrator/config.json");
    assert_eq!(
        default_encryption_key_path_for(cfg),
        PathBuf::from("/etc/bullastrator/encryption.key")
    );
}

#[test]
fn loads_legacy_config_without_new_fields() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("bullastrator_cfg_{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    let cfg_path = dir.join("config.json");
    fs::write(
        &cfg_path,
        r##"{
            "port": 4000,
            "database_path": "/tmp/test.db",
            "theme_color": "#123456",
            "vpn_restricted": true,
            "bind_address": "0.0.0.0"
        }"##,
    )
    .unwrap();

    let loaded = load_config(&cfg_path).unwrap();
    assert_eq!(loaded.port, 4000);
    assert_eq!(loaded.encryption_key_path, dir.join("encryption.key"));
    assert!(loaded.vpn_restricted);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn resolves_theme_color_presets_and_hex() {
    assert_eq!(resolve_theme_color("1").unwrap(), DEFAULT_THEME);
    assert_eq!(resolve_theme_color("2").unwrap(), "#2196F3");
    assert_eq!(resolve_theme_color("indigo").unwrap(), "#3F51B5");
    assert_eq!(resolve_theme_color("#abc").unwrap(), "#ABC");
    assert_eq!(resolve_theme_color("ff5722").unwrap(), "#FF5722");
    assert!(resolve_theme_color("0").is_err());
    assert!(resolve_theme_color("99").is_err());
    assert!(resolve_theme_color("not-a-color").is_err());
}
