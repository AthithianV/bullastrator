use std::fs;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use bullastrator_core::utils::keychain::{generate_encoded_key, validate_key, write_key_file};

#[test]
fn validate_key_rejects_invalid_length_and_base64() {
    assert!(validate_key("").is_err());
    assert!(validate_key("not-base64!!!").is_err());
    assert!(validate_key(&STANDARD.encode([1_u8; 16])).is_err());

    let valid = generate_encoded_key();
    assert_eq!(validate_key(&format!("  {valid}\n")).unwrap(), valid);
}

#[test]
fn write_key_file_creates_and_reads_valid_key() {
    let dir = std::env::temp_dir().join(format!("bullastrator_key_test_{}", uuid::Uuid::new_v4()));
    let key_path = dir.join("encryption.key");
    let key = generate_encoded_key();

    write_key_file(&key_path, &key).unwrap();
    let stored = fs::read_to_string(&key_path).unwrap();
    assert_eq!(validate_key(&stored).unwrap(), key);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&key_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    let _ = fs::remove_dir_all(&dir);
}
