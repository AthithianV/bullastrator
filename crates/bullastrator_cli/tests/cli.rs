use std::net::{IpAddr, Ipv4Addr};

use anyhow::Result;
use bullastrator_cli::cli::{Command, SetupOverrides, StartOptions, parse_args};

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
        "--backend-url",
        "https://queues.example.com",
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
}

#[test]
fn rejects_zero_port_and_unknown_commands() {
    assert!(parse(&["start", "--port", "0"]).is_err());
    assert!(parse(&["unknown"]).is_err());
}
