use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use bullastrator_cli::updater::{
    DEFAULT_PUBLIC_KEY, ReleaseAsset, ReleaseManifest, extract_binary_from_tar_gz,
    is_update_available, replace_executable, select_asset, target_candidates_for,
    verify_minisign_signature, verify_sha256,
};
use flate2::{Compression, write::GzEncoder};
use sha2::{Digest, Sha256};

const TEST_PAYLOAD: &[u8] = b"bullastrator-test-payload";
const TEST_PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDdFREJEODI0MUIxQ0E2QjcKUldTM3Bod2JKTmpiZnFqVGFIYXlMd0NZczJDMXJ1RXpyYTRFYXBBSXVPdnhXMC8wV2M0UlBsQkwK";
const TEST_SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTM3Bod2JKTmpiZmg3SDZJTWRyTGlJTTFLODgrREJJN0t5cElLblNrRURQNmtNN1V0eUxkeWZ1cUJ3YkJKWno4OWNjR3AxUXJmNHlqZUFhNG9ac1FCWlh1aXBlV3I0aEFRPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk2NzkxNjg3CWZpbGU6cGF5bG9hZC5iaW4KYlVaVlFFaFhwZDNmVGprUEVuSTJtRklDWDVsSGtZcmhFUm5nalVPYS96TWRYUXJOOVJFRldHMTNoRVNpRzh3YUI0d2owcjlCVlZmeU0rdytJOUt2QUE9PQo=";

#[test]
fn compares_semver_versions() {
    assert!(is_update_available("0.2.5", "0.2.6").unwrap());
    assert!(is_update_available("0.2.5", "v0.3.0").unwrap());
    assert!(!is_update_available("0.2.5", "0.2.5").unwrap());
    assert!(!is_update_available("0.2.6", "0.2.5").unwrap());
    assert!(is_update_available("0.2.5", "not-a-version").is_err());
}

#[test]
fn selects_matching_target_asset() {
    let mut assets = BTreeMap::new();
    assets.insert(
        "x86_64-unknown-linux-gnu".to_string(),
        ReleaseAsset {
            url: "https://example.com/x86_64.tar.gz".to_string(),
            sha256: "a".repeat(64),
            signature: TEST_SIGNATURE.to_string(),
        },
    );
    let manifest = ReleaseManifest {
        version: "0.2.6".to_string(),
        assets,
    };

    let candidates = target_candidates_for("linux", "x86_64").unwrap();
    let (target, asset) = select_asset(&manifest, candidates).unwrap();
    assert_eq!(target, "x86_64-unknown-linux-gnu");
    assert_eq!(asset.url, "https://example.com/x86_64.tar.gz");

    let missing = target_candidates_for("linux", "aarch64").unwrap();
    assert!(select_asset(&manifest, missing).is_err());

    assert!(target_candidates_for("macos", "aarch64").is_err());
    assert!(target_candidates_for("macos", "x86_64").is_err());
    assert!(target_candidates_for("windows", "x86_64").is_err());
}

#[test]
fn verifies_minisign_signature_and_rejects_tampering() {
    verify_minisign_signature(TEST_PAYLOAD, TEST_SIGNATURE, TEST_PUBKEY).unwrap();

    // Also supports raw unencoded minisign text.
    let raw_pubkey = String::from_utf8(STANDARD.decode(TEST_PUBKEY).unwrap()).unwrap();
    let raw_sig = String::from_utf8(STANDARD.decode(TEST_SIGNATURE).unwrap()).unwrap();
    verify_minisign_signature(TEST_PAYLOAD, &raw_sig, &raw_pubkey).unwrap();

    // Rejects modified data, mismatched key, and malformed/empty signatures.
    assert!(verify_minisign_signature(b"tampered-payload", TEST_SIGNATURE, TEST_PUBKEY).is_err());
    assert!(verify_minisign_signature(TEST_PAYLOAD, TEST_SIGNATURE, DEFAULT_PUBLIC_KEY).is_err());
    assert!(verify_minisign_signature(TEST_PAYLOAD, "", TEST_PUBKEY).is_err());
    assert!(verify_minisign_signature(TEST_PAYLOAD, "not-valid-base64!!!", TEST_PUBKEY).is_err());
}

#[test]
fn verifies_sha256_and_extracts_binary_and_replaces_exe() {
    let payload = b"#!/bin/sh\necho updated\n";

    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    {
        let mut tar = tar::Builder::new(&mut encoder);
        let mut header = tar::Header::new_gnu();
        header.set_size(payload.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        tar.append_data(&mut header, "bin/bullastrator", &payload[..])
            .unwrap();
        tar.finish().unwrap();
    }
    let archive_bytes = encoder.finish().unwrap();

    let digest = hex::encode(Sha256::digest(&archive_bytes));
    verify_sha256(&archive_bytes, &digest).unwrap();
    assert!(verify_sha256(&archive_bytes, &"0".repeat(64)).is_err());

    let extracted = extract_binary_from_tar_gz(&archive_bytes, "bullastrator").unwrap();
    assert_eq!(extracted, payload);

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("bullastrator_upd_{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    let exe_path = dir.join("bullastrator");
    let mut old = fs::File::create(&exe_path).unwrap();
    old.write_all(b"old-binary").unwrap();

    replace_executable(&exe_path, &extracted).unwrap();
    assert_eq!(fs::read(&exe_path).unwrap(), payload);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&exe_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755);
    }

    let _ = fs::remove_dir_all(&dir);
}
