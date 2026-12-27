use std::collections::HashMap;

use bullastrator_core::models::job::{Job, JobDataResponse, JobFilterType, TimeOperator};
use bullastrator_core::services::job::{
    ParsedJobFilters, clamp_search_match_limit, merge_job_data_response,
};

#[test]
fn merge_job_data_without_failed_reason_returns_raw_data() {
    let response = JobDataResponse {
        count: 2,
        jobs: vec![r#"{"id":1}"#.to_string(), r#"[1,2]"#.to_string()],
        failed_reasons: vec![Some("boom".to_string()), None],
    };

    let merged = merge_job_data_response(response, false).unwrap();
    assert_eq!(
        merged,
        vec![serde_json::json!({"id": 1}), serde_json::json!([1, 2])]
    );
}

#[test]
fn merge_job_data_attaches_failed_reason_to_objects_and_wraps_non_objects() {
    let response = JobDataResponse {
        count: 3,
        jobs: vec![
            r#"{"id":1}"#.to_string(),
            r#"{"id":2}"#.to_string(),
            r#"["a"]"#.to_string(),
        ],
        failed_reasons: vec![
            Some("timeout".to_string()),
            None,
            Some("bad input".to_string()),
        ],
    };

    let merged = merge_job_data_response(response, true).unwrap();
    assert_eq!(
        merged,
        vec![
            serde_json::json!({"id": 1, "failedReason": "timeout"}),
            serde_json::json!({"id": 2, "failedReason": null}),
            serde_json::json!({"data": ["a"], "failedReason": "bad input"}),
        ]
    );
}

#[test]
fn deserializes_legacy_and_new_job_filters() {
    let legacy: JobFilterType =
        serde_json::from_str(r#"{"type":"Keyword","value":"order"}"#).unwrap();
    assert_eq!(
        legacy,
        JobFilterType::Keyword {
            value: "order".to_string(),
            negate: false
        }
    );

    let negated: JobFilterType =
        serde_json::from_str(r#"{"type":"FailedReason","value":"timeout","negate":true}"#)
            .unwrap();
    assert_eq!(
        negated,
        JobFilterType::FailedReason {
            value: "timeout".to_string(),
            negate: true
        }
    );

    let ts: JobFilterType =
        serde_json::from_str(r#"{"type":"Timestamp","value":1700000000000,"operator":"lte"}"#)
            .unwrap();
    assert_eq!(
        ts,
        JobFilterType::Timestamp {
            value: 1_700_000_000_000,
            operator: TimeOperator::Lte
        }
    );
}

#[test]
fn matches_job_fields_handles_negation_and_timestamp() {
    let filters = vec![
        JobFilterType::JobId {
            value: "99".to_string(),
            negate: true,
        },
        JobFilterType::Keyword {
            value: "secret".to_string(),
            negate: true,
        },
        JobFilterType::FailedReason {
            value: "timeout".to_string(),
            negate: false,
        },
        JobFilterType::Timestamp {
            value: 1_000,
            operator: TimeOperator::Gte,
        },
    ];
    let parsed = ParsedJobFilters::from_filters(&filters);
    assert!(parsed.exact_job_id.is_none());
    assert_eq!(parsed.exclude_job_id.as_deref(), Some("99"));
    assert!(parsed.has_any_filter());

    assert!(parsed.matches_job_fields("1", Some("ok"), Some("timeout error"), Some(1_000)));
    assert!(!parsed.matches_job_fields("99", Some("ok"), Some("timeout error"), Some(1_000)));
    assert!(!parsed.matches_job_fields("1", Some("secret"), Some("timeout error"), Some(1_000)));
    assert!(!parsed.matches_job_fields("1", Some("ok"), Some("other error"), Some(1_000)));
    assert!(!parsed.matches_job_fields("1", Some("ok"), Some("timeout error"), Some(999)));
    assert!(!parsed.matches_job_fields("1", Some("ok"), Some("timeout error"), None));

    // Negated keyword/reason should pass when the field is missing (nil)
    let exclude_only = ParsedJobFilters::from_filters(&[
        JobFilterType::Keyword {
            value: "spam".to_string(),
            negate: true,
        },
        JobFilterType::FailedReason {
            value: "fatal".to_string(),
            negate: true,
        },
        JobFilterType::Timestamp {
            value: 500,
            operator: TimeOperator::Lte,
        },
    ]);
    assert!(exclude_only.matches_job_fields("1", None, None, Some(500)));
    assert!(!exclude_only.matches_job_fields("1", None, None, Some(501)));
}

#[test]
fn parses_attempts_made_from_atm_with_legacy_fallback() {
    let from_atm = Job::from_hmget_values(
        "1".to_string(),
        &[
            Some("send-email".to_string()),
            Some("1700000000000".to_string()),
            None,
            Some("0".to_string()),
            Some("0".to_string()),
            Some("3".to_string()),
            None,
            Some("1".to_string()),
        ],
    );
    assert_eq!(from_atm.attempts_made, 3);

    let from_legacy = Job::from_hmget_values(
        "2".to_string(),
        &[
            Some("send-email".to_string()),
            Some("1700000000000".to_string()),
            None,
            Some("0".to_string()),
            Some("0".to_string()),
            None,
            None,
            Some("2".to_string()),
        ],
    );
    assert_eq!(from_legacy.attempts_made, 2);

    let mut map = HashMap::new();
    map.insert("name".to_string(), "billing".to_string());
    map.insert("atm".to_string(), "4".to_string());
    assert_eq!(Job::from_map("3".to_string(), &map).attempts_made, 4);

    let mut legacy_map = HashMap::new();
    legacy_map.insert("name".to_string(), "billing".to_string());
    legacy_map.insert("attemptsMade".to_string(), "5".to_string());
    assert_eq!(Job::from_map("4".to_string(), &legacy_map).attempts_made, 5);
}

#[test]
fn clamps_search_match_limit_to_safe_bounds() {
    assert_eq!(clamp_search_match_limit(0), 50);
    assert_eq!(clamp_search_match_limit(25), 25);
    assert_eq!(clamp_search_match_limit(50), 50);
    assert_eq!(clamp_search_match_limit(100), 100);
    assert_eq!(clamp_search_match_limit(250), 250);
    assert_eq!(clamp_search_match_limit(500), 250);
    assert_eq!(clamp_search_match_limit(10_000), 250);
}
