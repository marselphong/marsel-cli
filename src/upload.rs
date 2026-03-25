use std::path::PathBuf;
use anyhow::{Context, Result};

/// Upload benchmark files to the Marsel API.
pub fn upload_files(
    base_url: &str,
    token: &str,
    project_id: &str,
    files: &[PathBuf],
    branch: Option<&str>,
    commit: Option<&str>,
    pr: Option<i32>,
) -> Result<()> {
    let client = reqwest::blocking::Client::new();

    // Read and concatenate all files into a single upload
    // For Criterion directory output, we combine multiple estimates.json files
    // into a single Generic JSON payload
    let content = if files.len() == 1 {
        std::fs::read_to_string(&files[0])
            .with_context(|| format!("Failed to read {}", files[0].display()))?
    } else {
        // Multiple files (e.g., Criterion directory) — check if they're estimates.json
        let is_criterion_dir = files.iter().all(|f| {
            f.file_name().map(|n| n == "estimates.json").unwrap_or(false)
        });

        if is_criterion_dir {
            convert_criterion_dir_to_json(files)?
        } else {
            // Multiple arbitrary files — upload the first one
            // (future: support multi-file upload)
            eprintln!("Warning: multiple files found, uploading first one only");
            std::fs::read_to_string(&files[0])
                .with_context(|| format!("Failed to read {}", files[0].display()))?
        }
    };

    // Build URL with query parameters
    let mut url = format!("{base_url}/api/v1/runs?projectId={project_id}");
    if let Some(b) = branch { url.push_str(&format!("&branch={b}")); }
    if let Some(c) = commit { url.push_str(&format!("&commitSha={c}")); }
    if let Some(p) = pr { url.push_str(&format!("&prNumber={p}")); }

    println!("Uploading to {base_url}...");

    let response = client
        .post(&url)
        .header("Authorization", format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .body(content)
        .send()
        .context("Failed to send request")?;

    let status = response.status();
    let body = response.text().unwrap_or_default();

    if status.is_success() || status.as_u16() == 202 {
        let data: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
        let run_id = data.get("runId").and_then(|v| v.as_str()).unwrap_or("unknown");
        let run_status = data.get("status").and_then(|v| v.as_str()).unwrap_or("unknown");
        println!("✓ Upload accepted");
        println!("  Run ID: {run_id}");
        println!("  Status: {run_status}");
    } else {
        eprintln!("✗ Upload failed (HTTP {status})");
        eprintln!("  {body}");
        std::process::exit(1);
    }

    Ok(())
}

/// Convert a set of Criterion estimates.json files into Marsel Generic JSON.
fn convert_criterion_dir_to_json(files: &[PathBuf]) -> Result<String> {
    let mut results = Vec::new();

    for file in files {
        let content = std::fs::read_to_string(file)
            .with_context(|| format!("Failed to read {}", file.display()))?;
        let data: serde_json::Value = serde_json::from_str(&content)
            .with_context(|| format!("Failed to parse {}", file.display()))?;

        // Extract benchmark name from path: target/criterion/{name}/new/estimates.json
        let name = file.ancestors()
            .nth(2) // Go up 2 levels from estimates.json → new → {name}
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "unknown".to_string());

        // Extract mean from estimates.json
        let mean_ns = data.get("mean")
            .and_then(|m| m.get("point_estimate"))
            .and_then(|v| v.as_f64())
            .map(|v| v as i64)
            .unwrap_or(0);

        if mean_ns > 0 {
            results.push(serde_json::json!({
                "name": name,
                "mean_ns": mean_ns
            }));
        }
    }

    let payload = serde_json::json!({
        "schema": "marsel/v1",
        "results": results
    });

    Ok(serde_json::to_string(&payload)?)
}
