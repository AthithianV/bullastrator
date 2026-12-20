use bullastrator_core::models::job::JobDataResponse;
use bullastrator_core::services::job::merge_job_data_response;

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
