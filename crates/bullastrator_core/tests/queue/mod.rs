use std::collections::HashMap;

use bullastrator_core::services::queue::{
    compute_timing_stats, parse_job_timing_point, parse_queue_workers_from_client_list,
    parse_raw_metrics, worker_from_client_map,
};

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

#[test]
fn parse_queue_workers_from_client_list_matches_unnamed_and_named_workers() {
    let list = "\
id=1 addr=10.0.0.1:40001 age=10 idle=1 flags=b db=0 name=bull:ZW1haWxz cmd=bzpopmin\n\
id=2 addr=10.0.0.2:40002 age=50 idle=0 flags=b db=0 name=bull:ZW1haWxz:w:worker-a cmd=bzpopmin\n\
id=3 addr=10.0.0.3:40003 age=90 idle=0 flags=b db=1 name=bull:ZW1haWxz cmd=bzpopmin\n\
id=4 addr=10.0.0.4:40004 age=90 idle=0 flags=b db=0 name=bull:b3RoZXI= cmd=bzpopmin\n\
id=5 addr=10.0.0.5:40005 age=90 idle=0 flags=N db=0 name= cmd=ping\n";

    let workers = parse_queue_workers_from_client_list(list, "bull", "emails", 0);
    assert_eq!(workers.len(), 2);
    // Sorted by age_secs desc
    assert_eq!(workers[0].id, "2");
    assert_eq!(workers[0].worker_name.as_deref(), Some("worker-a"));
    assert_eq!(workers[0].ip, "10.0.0.2");
    assert_eq!(workers[1].id, "1");
    assert_eq!(workers[1].worker_name, None);
    assert_eq!(workers[1].raw_name, "bull:ZW1haWxz");
}

#[test]
fn parse_raw_metrics_reverses_series_and_handles_missing_fields() {
    let raw = redis::Value::Array(vec![
        redis::Value::Array(vec![
            redis::Value::BulkString(b"42".to_vec()),
            redis::Value::BulkString(b"1700000000".to_vec()),
            redis::Value::Nil,
        ]),
        redis::Value::Array(vec![
            redis::Value::BulkString(b"5".to_vec()),
            redis::Value::BulkString(b"2".to_vec()),
            redis::Value::Int(8),
        ]),
        redis::Value::Int(12),
    ]);

    let series = parse_raw_metrics(raw);
    assert_eq!(series.total_count, 42);
    assert_eq!(series.prev_ts, 1_700_000_000);
    assert_eq!(series.prev_count, 0);
    assert_eq!(series.available_points, 12);
    // Reversed from newest-first [5, 2, 8] -> oldest-first [8, 2, 5]
    assert_eq!(series.data, vec![8, 2, 5]);
    assert_eq!(series.window_total, 15);
    assert_eq!(series.peak_per_min, 8);
    assert!((series.avg_per_min - 5.0).abs() < f64::EPSILON);

    let empty = parse_raw_metrics(redis::Value::Nil);
    assert_eq!(empty.total_count, 0);
    assert_eq!(empty.available_points, 0);
    assert!(empty.data.is_empty());
    assert_eq!(empty.avg_per_min, 0.0);
}

#[test]
fn parse_job_timing_point_computes_durations_and_skips_incomplete_jobs() {
    let point = parse_job_timing_point(
        "job-1".into(),
        "completed",
        (
            Some("1000".into()),
            Some("1150".into()),
            Some("1400".into()),
        ),
    )
    .unwrap();
    assert_eq!(point.id, "job-1");
    assert_eq!(point.status, "completed");
    assert_eq!(point.finished_on, 1400);
    assert_eq!(point.response_ms, 150);
    assert_eq!(point.process_ms, 250);

    // Missing processedOn or finishedOn should be skipped
    assert!(
        parse_job_timing_point(
            "job-2".into(),
            "failed",
            (Some("1000".into()), None, Some("1400".into()))
        )
        .is_none()
    );
    assert!(
        parse_job_timing_point(
            "job-3".into(),
            "failed",
            (Some("1000".into()), Some("1100".into()), None)
        )
        .is_none()
    );
}
