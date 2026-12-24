use std::process::Command;

fn resolve_app_version() -> String {
    if let Ok(raw) = std::env::var("T4A_VERSION") {
        let trimmed = raw.trim().trim_start_matches('v');
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Ok(output) = Command::new("node")
        .arg("../../scripts/version.mjs")
        .output()
        && output.status.success()
    {
        let ver = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !ver.is_empty() {
            return ver;
        }
    }
    std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.1".to_string())
}

fn main() {
    println!("cargo:rerun-if-env-changed=T4A_VERSION");
    println!("cargo:rustc-env=T4A_APP_VERSION={}", resolve_app_version());

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!(
            r#"cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"#
        );
    }
    tauri_build::build();
}
