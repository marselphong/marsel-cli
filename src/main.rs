use anyhow::{Context, Result};
use clap::{Parser, Subcommand};

mod config;
mod detect;
mod upload;

#[derive(Parser)]
#[command(name = "marsel", about = "Marsel benchmark upload tool")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Upload benchmark results to Marsel
    Upload {
        /// Path to benchmark results (auto-detect if omitted)
        path: Option<String>,

        /// Override auto-detected branch
        #[arg(long)]
        branch: Option<String>,

        /// Override auto-detected commit SHA
        #[arg(long)]
        commit: Option<String>,

        /// Override auto-detected PR number
        #[arg(long)]
        pr: Option<i32>,

        /// Marsel API base URL
        #[arg(long, env = "MARSEL_URL", default_value = "http://localhost:5261")]
        url: String,

        /// Marsel API token
        #[arg(long, env = "MARSEL_TOKEN")]
        token: Option<String>,

        /// Project ID
        #[arg(long, env = "MARSEL_PROJECT_ID")]
        project_id: Option<String>,

        /// Show what would be uploaded without uploading
        #[arg(long)]
        dry_run: bool,
    },

    /// Show current status and configuration
    Status,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Upload {
            path, branch, commit, pr, url, token, project_id, dry_run,
        } => {
            let token = token.context("MARSEL_TOKEN is required. Set it as an environment variable or use --token")?;
            let project_id = project_id.context("MARSEL_PROJECT_ID is required. Set it as an environment variable or use --project-id")?;

            let branch = branch.or_else(|| detect::branch());
            let commit = commit.or_else(|| detect::commit_sha());
            let pr = pr.or_else(|| detect::pr_number());

            let files = detect::find_benchmark_files(path.as_deref())?;
            if files.is_empty() {
                eprintln!("No benchmark result files found.");
                eprintln!("Looked in: target/criterion/, BenchmarkDotNet.Artifacts/results/");
                eprintln!("Specify a path: marsel upload ./path/to/results.json");
                std::process::exit(1);
            }

            println!("Found {} file(s) to upload", files.len());
            for f in &files {
                println!("  → {}", f.display());
            }
            if let Some(ref b) = branch { println!("  Branch: {b}"); }
            if let Some(ref c) = commit { println!("  Commit: {c}"); }
            if let Some(p) = pr { println!("  PR: #{p}"); }

            if dry_run {
                println!("\n(dry run — nothing uploaded)");
                return Ok(());
            }

            upload::upload_files(&url, &token, &project_id, &files, branch.as_deref(), commit.as_deref(), pr)?;
        }

        Commands::Status => {
            println!("Marsel CLI v{}", env!("CARGO_PKG_VERSION"));
            println!();
            if let Ok(token) = std::env::var("MARSEL_TOKEN") {
                println!("Token: {}...", &token[..token.len().min(12)]);
            } else {
                println!("Token: not set (set MARSEL_TOKEN)");
            }
            if let Ok(pid) = std::env::var("MARSEL_PROJECT_ID") {
                println!("Project: {pid}");
            } else {
                println!("Project: not set (set MARSEL_PROJECT_ID)");
            }
            if let Some(branch) = detect::branch() {
                println!("Branch: {branch}");
            }
            if let Some(sha) = detect::commit_sha() {
                println!("Commit: {sha}");
            }
        }
    }

    Ok(())
}
