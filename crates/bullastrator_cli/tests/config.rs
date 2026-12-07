use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use bullastrator_cli::config::{default_encryption_key_path_for, load_config};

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
