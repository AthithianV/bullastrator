use bullastrator_web::frontend::{
    FrontendRuntimeConfig, inject_runtime_config, should_not_fallback_to_spa,
};

#[test]
fn injects_config_before_head_close_and_escapes_script_tags() {
    let html = "<!doctype html><html><head><title>App</title></head><body></body></html>";
    let config = FrontendRuntimeConfig {
        theme_color: "#00CADB".to_string(),
    };

    let result = inject_runtime_config(html, &config);
    assert!(result.contains(r##"window.__BULLASTRATOR_CONFIG__={"apiUrl":"https://example.com<\/script>","themeColor":"#00CADB"};</script></head>"##));
}

#[test]
fn spa_fallback_skips_assets_and_allows_routes() {
    assert!(should_not_fallback_to_spa("/_app/immutable/entry/app.js"));
    assert!(should_not_fallback_to_spa("/favicon.png"));
    assert!(should_not_fallback_to_spa("/robots.txt"));
    assert!(!should_not_fallback_to_spa("/"));
    assert!(!should_not_fallback_to_spa("/login"));
    assert!(!should_not_fallback_to_spa("/register"));
}
