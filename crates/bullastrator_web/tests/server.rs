use bullastrator_web::server::extract_origin;

#[test]
fn extract_origin_strips_path_and_query() {
    assert_eq!(
        extract_origin("https://queues.example.com/app?x=1"),
        Some("https://queues.example.com".to_string())
    );
    assert_eq!(
        extract_origin("HTTP://10.0.0.5:3000/"),
        Some("http://10.0.0.5:3000".to_string())
    );
    assert_eq!(extract_origin(""), None);
    assert_eq!(extract_origin("ftp://example.com"), None);
}
