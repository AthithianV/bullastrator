use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let build_dir = manifest_dir.join("../../build");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let generated_path = out_dir.join("embedded_frontend.rs");

    println!("cargo:rerun-if-changed={}", build_dir.display());

    let mut files = Vec::new();
    let has_frontend = build_dir.join("index.html").is_file();
    if has_frontend {
        collect_files(&build_dir, &build_dir, &mut files);
        files.sort_by(|a, b| a.0.cmp(&b.0));
    }

    let mut out = fs::File::create(&generated_path).expect("create embedded_frontend.rs");
    writeln!(
        out,
        "pub const HAS_EMBEDDED_FRONTEND: bool = {};",
        has_frontend
    )
    .expect("write HAS_EMBEDDED_FRONTEND");
    writeln!(
        out,
        "pub static EMBEDDED_ASSETS: &[(&str, &[u8], &str)] = &["
    )
    .expect("write EMBEDDED_ASSETS header");

    for (web_path, abs_path) in files {
        let mime = mime_type_for(&web_path);
        println!("cargo:rerun-if-changed={}", abs_path.display());
        writeln!(
            out,
            "    ({web_path:?}, include_bytes!({:?}), {mime:?}),",
            abs_path.to_string_lossy()
        )
        .expect("write asset entry");
    }

    writeln!(out, "];").expect("write EMBEDDED_ASSETS footer");
}

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    println!("cargo:rerun-if-changed={}", dir.display());
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, out);
        } else if path.is_file() {
            if let Ok(rel) = path.strip_prefix(root) {
                let web_path = format!("/{}", rel.to_string_lossy().replace('\\', "/"));
                let abs = fs::canonicalize(&path).unwrap_or(path);
                out.push((web_path, abs));
            }
        }
    }
}

fn mime_type_for(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());

    match ext.as_deref() {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "application/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("txt") => "text/plain; charset=utf-8",
        Some("map") => "application/json; charset=utf-8",
        _ => "application/octet-stream",
    }
}
