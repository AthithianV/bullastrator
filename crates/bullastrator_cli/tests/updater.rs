use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    time::{SystemTime, UNIX_EPOCH},
};

use bullastrator_cli::updater::{
    ReleaseAsset, ReleaseManifest, extract_binary_from_tar_gz, is_update_available,
    replace_executable, select_asset, target_candidates_for, verify_sha256,
};
use flate2::{Compression, write::GzEncoder};
use sha2::{Digest, Sha256};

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
