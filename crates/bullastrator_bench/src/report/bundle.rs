use super::fmt_bytes_kb;
use crate::models::BundleReport;

pub fn print_bundle_markdown(report: &BundleReport) {
    println!(
        "_Platform: `{}/{}` | Build dir: `{}` | Files: `{}`_\n",
        report.os, report.arch, report.build_dir, report.file_count,
    );

    println!("## Frontend Bundle Totals\n");
    println!("| Category | Raw | Gzip |");
    println!("| --- | ---: | ---: |");
    println!(
        "| JavaScript | {} | {} |",
        fmt_bytes_kb(report.js_raw_bytes),
        fmt_bytes_kb(report.js_gzip_bytes),
    );
    println!(
        "| CSS | {} | {} |",
        fmt_bytes_kb(report.css_raw_bytes),
        fmt_bytes_kb(report.css_gzip_bytes),
    );
    println!(
        "| HTML | {} | {} |",
        fmt_bytes_kb(report.html_raw_bytes),
        fmt_bytes_kb(report.html_gzip_bytes),
    );
    println!(
        "| Other (fonts/images/etc.) | {} | {} |",
        fmt_bytes_kb(report.other_raw_bytes),
        fmt_bytes_kb(report.other_gzip_bytes),
    );
    println!(
        "| **Total** | **{}** | **{}** |",
        fmt_bytes_kb(report.total_raw_bytes),
        fmt_bytes_kb(report.total_gzip_bytes),
    );

    if !report.largest_assets.is_empty() {
        println!("\n## Largest Assets\n");
        println!("| Asset | Type | Raw | Gzip |");
        println!("| --- | --- | ---: | ---: |");
        for a in &report.largest_assets {
            println!(
                "| `{}` | {} | {} | {} |",
                a.path,
                a.kind,
                fmt_bytes_kb(a.raw_bytes),
                fmt_bytes_kb(a.gzip_bytes),
            );
        }
    }
}
