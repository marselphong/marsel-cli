use std::path::{Path, PathBuf};
use std::process::Command;
use anyhow::Result;
use walkdir::WalkDir;

/// Auto-detect benchmark result files.
pub fn find_benchmark_files(explicit_path: Option<&str>) -> Result<Vec<PathBuf>> {
    if let Some(path) = explicit_path {
        let p = Path::new(path);
        if p.is_file() {
            return Ok(vec![p.to_path_buf()]);
        }
        if p.is_dir() {
            return find_files_in_dir(p);
        }
        anyhow::bail!("Path not found: {path}");
    }

    // Auto-detect from well-known locations
    let mut files = Vec::new();

    // Criterion: target/criterion/*/new/estimates.json
    let criterion_dir = Path::new("target/criterion");
    if criterion_dir.is_dir() {
        for entry in WalkDir::new(criterion_dir).min_depth(2).max_depth(3) {
            let entry = entry?;
            if entry.file_name() == "estimates.json"
                && entry.path().parent().map(|p| p.file_name().map(|n| n == "new")).flatten().unwrap_or(false)
            {
                files.push(entry.into_path());
            }
        }
    }

    // BenchmarkDotNet: BenchmarkDotNet.Artifacts/results/*-report.json
    let bdn_dir = Path::new("BenchmarkDotNet.Artifacts/results");
    if bdn_dir.is_dir() {
        for entry in std::fs::read_dir(bdn_dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with("-report.json") || name.ends_with("-report-full.json") {
                files.push(entry.path());
            }
        }
    }

    Ok(files)
}

fn find_files_in_dir(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in WalkDir::new(dir) {
        let entry = entry?;
        if entry.file_type().is_file() && entry.path().extension().map(|e| e == "json").unwrap_or(false) {
            files.push(entry.into_path());
        }
    }
    Ok(files)
}

/// Detect current git branch.
pub fn branch() -> Option<String> {
    // GitHub Actions
    if let Ok(head_ref) = std::env::var("GITHUB_HEAD_REF") {
        if !head_ref.is_empty() { return Some(head_ref); }
    }
    if let Ok(ref_name) = std::env::var("GITHUB_REF_NAME") {
        return Some(ref_name);
    }
    // Azure DevOps
    if let Ok(branch) = std::env::var("BUILD_SOURCEBRANCH") {
        return Some(branch.trim_start_matches("refs/heads/").to_string());
    }
    // Git
    Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// Detect current commit SHA.
pub fn commit_sha() -> Option<String> {
    if let Ok(sha) = std::env::var("GITHUB_SHA") {
        return Some(sha);
    }
    if let Ok(sha) = std::env::var("BUILD_SOURCEVERSION") {
        return Some(sha);
    }
    Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// Detect PR number from CI environment.
pub fn pr_number() -> Option<i32> {
    // GitHub Actions: GITHUB_REF = refs/pull/123/merge
    if let Ok(gh_ref) = std::env::var("GITHUB_REF") {
        if let Some(num) = gh_ref
            .strip_prefix("refs/pull/")
            .and_then(|s| s.strip_suffix("/merge"))
            .and_then(|s| s.parse().ok())
        {
            return Some(num);
        }
    }
    // Azure DevOps
    if let Ok(pr) = std::env::var("SYSTEM_PULLREQUEST_PULLREQUESTNUMBER") {
        return pr.parse().ok();
    }
    None
}
