use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct BundleAsset {
    pub path: String,
    pub kind: String,
    pub raw_bytes: u64,
    pub gzip_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct BundleReport {
    pub os: String,
    pub arch: String,
    pub build_dir: String,
    pub file_count: usize,
    pub js_raw_bytes: u64,
    pub js_gzip_bytes: u64,
    pub css_raw_bytes: u64,
    pub css_gzip_bytes: u64,
    pub html_raw_bytes: u64,
    pub html_gzip_bytes: u64,
    pub other_raw_bytes: u64,
    pub other_gzip_bytes: u64,
    pub total_raw_bytes: u64,
    pub total_gzip_bytes: u64,
    pub largest_assets: Vec<BundleAsset>,
}
