use std::collections::HashMap;

use bullastrator_core::services::queue::{compute_timing_stats, worker_from_client_map};

#[test]
fn worker_from_client_map_filters_db_and_extracts_worker_name_and_ipv6() {
    let mut named = HashMap::new();
    named.insert("id".into(), "2".into());
    named.insert("addr".into(), "10.0.0.6:50002".into());
    named.insert("age".into(), "3600".into());
    named.insert("idle".into(), "0".into());
    named.insert("flags".into(), "b".into());
    named.insert("db".into(), "0".into());
    named.insert("name".into(), "emails".into());
    named.insert("rawname".into(), "bull:ZW1haWxz:w:worker-a".into());
    named.insert("cmd".into(), "evalsha".into());

    let worker = worker_from_client_map(named, 0).unwrap();
    assert_eq!(worker.id, "2");
    assert_eq!(worker.ip, "10.0.0.6");
    assert_eq!(worker.port, "50002");
    assert_eq!(worker.age_secs, 3600);
    assert_eq!(worker.worker_name.as_deref(), Some("worker-a"));

    let mut wrong_db = HashMap::new();
    wrong_db.insert("id".into(), "3".into());
    wrong_db.insert("db".into(), "1".into());
    wrong_db.insert("rawname".into(), "bull:ZW1haWxz".into());
    assert!(worker_from_client_map(wrong_db, 0).is_none());

    let mut ipv6 = HashMap::new();
    ipv6.insert("id".into(), "5".into());
    ipv6.insert("addr".into(), "[::1]:63790".into());
    ipv6.insert("db".into(), "0".into());
    ipv6.insert("rawname".into(), "bull:ZW1haWxz".into());
    let ipv6_worker = worker_from_client_map(ipv6, 0).unwrap();
    assert_eq!(ipv6_worker.ip, "::1");
    assert_eq!(ipv6_worker.port, "63790");
    assert_eq!(ipv6_worker.worker_name, None);
}

#[test]
fn compute_timing_stats_calculates_summary_and_handles_empty_input() {
    let empty = compute_timing_stats(&[]);
    assert_eq!(empty.sample_count, 0);
    assert_eq!(empty.avg_ms, 0.0);

    let stats = compute_timing_stats(&[100, 20, 40, 60, 80]);
    assert_eq!(stats.sample_count, 5);
    assert_eq!(stats.min_ms, 20);
    assert_eq!(stats.p50_ms, 60);
    assert_eq!(stats.p95_ms, 100);
    assert_eq!(stats.max_ms, 100);
    assert!((stats.avg_ms - 60.0).abs() < f64::EPSILON);
}
