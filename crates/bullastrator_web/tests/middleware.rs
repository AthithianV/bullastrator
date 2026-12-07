use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use bullastrator_web::middleware::is_private_or_vpn_ip;

#[test]
fn detects_private_and_vpn_ips() {
    assert!(is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(
        127, 0, 0, 1
    ))));
    assert!(is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 5))));
    assert!(is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(
        172, 16, 1, 2
    ))));
    assert!(is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(
        192, 168, 1, 10
    ))));
    assert!(is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(
        100, 64, 0, 1
    ))));
    assert!(is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(
        100, 127, 255, 254
    ))));
    assert!(!is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))));
    assert!(!is_private_or_vpn_ip(IpAddr::V4(Ipv4Addr::new(
        100, 128, 0, 1
    ))));
    assert!(is_private_or_vpn_ip(IpAddr::V6(Ipv6Addr::LOCALHOST)));
    assert!(is_private_or_vpn_ip(IpAddr::V6("fd00::1".parse().unwrap())));
}
