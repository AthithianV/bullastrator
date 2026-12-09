use std::net::{IpAddr, Ipv4Addr};

use anyhow::Result;
use bullastrator_cli::cli::{Command, SetupOverrides, StartOptions, UpdateOptions, parse_args};

fn parse(parts: &[&str]) -> Result<Command> {
    parse_args(parts.iter().map(|s| (*s).to_string()))
}

#[test]
fn parses_start_with_overrides() {
    let cmd = parse(&[
        "start",
        "--bind",
        "0.0.0.0",
        "--port=8080",
        "--non-interactive",
        "--vpn-restricted",
    ])
    .unwrap();

    assert_eq!(
        cmd,
        Command::Start(StartOptions {
            config_path: None,
            reconfigure: false,
            non_interactive: true,
            overrides: SetupOverrides {
                port: Some(8080),
                bind_address: Some(IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
                vpn_restricted: Some(true),
                ..Default::default()
            },
        })
    );

    let no_vpn = parse(&["start", "--no-vpn-restricted"]).unwrap();
    assert_eq!(
        no_vpn,
        Command::Start(StartOptions {
            overrides: SetupOverrides {
                vpn_restricted: Some(false),
                ..Default::default()
            },
            ..Default::default()
        })
    );

    let eq_vpn = parse(&["start", "--vpn-restricted=false"]).unwrap();
    assert_eq!(
        eq_vpn,
        Command::Start(StartOptions {
            overrides: SetupOverrides {
                vpn_restricted: Some(false),
                ..Default::default()
            },
            ..Default::default()
        })
    );
}

#[test]
fn parses_update_flags() {
    let cmd = parse(&[
        "update",
        "--check",
        "--force",
        "--manifest-url=https://mirror.example.com/cli-latest.json",
        "--pubkey",
        "test-pubkey",
    ])
    .unwrap();

    assert_eq!(
        cmd,
        Command::Update(UpdateOptions {
            check: true,
            force: true,
            manifest_url: Some("https://mirror.example.com/cli-latest.json".to_string()),
            pubkey: Some("test-pubkey".to_string()),
        })
    );
}

#[test]
fn rejects_zero_port_and_unknown_commands() {
    assert!(parse(&["start", "--port", "0"]).is_err());
    assert!(parse(&["unknown"]).is_err());
    assert!(parse(&["update", "--unknown"]).is_err());
}
