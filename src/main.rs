mod commands;
mod config;
mod value;

use anyhow::Result;
use clap::{Parser, Subcommand};
use config::Config;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "nanoconf")]
#[command(about = "Nanobot configuration CLI tool", long_about = None)]
#[command(version = env!("CARGO_PKG_VERSION"))]
#[command(propagate_version = true)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Get {
        #[arg(short, long, default_value = "~/.nanobot/config.json")]
        config: PathBuf,
        path: Option<String>,
    },
    Set {
        #[arg(short, long, default_value = "~/.nanobot/config.json")]
        config: PathBuf,
        #[arg(short, long)]
        dry_run: bool,
        path: String,
        value: String,
    },
    List {
        #[arg(short, long, default_value = "~/.nanobot/config.json")]
        config: PathBuf,
        path: Option<String>,
    },
    Migrate {
        #[arg(short, long)]
        old: PathBuf,
        #[arg(short, long)]
        new: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(short, long)]
        dry_run: bool,
    },
    Diff {
        old: PathBuf,
        new: PathBuf,
    },
}

fn expand_tilde(path: &Path) -> PathBuf {
    if let Some(rest) = path.to_str().and_then(|s| s.strip_prefix("~/")) {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home).join(rest)
    } else {
        path.to_path_buf()
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Get { config, path } => {
            let config_path = expand_tilde(&config);
            let cfg = Config::read(&config_path)?;
            let value = commands::handle_get(&cfg, path.as_deref())?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }

        Commands::Set {
            config,
            dry_run,
            path,
            value,
        } => {
            let config_path = expand_tilde(&config);
            let mut cfg = Config::load(&config_path)?;
            commands::handle_set(&mut cfg, &path, &value, dry_run, config_path.as_path())?;
        }

        Commands::List { config, path } => {
            let config_path = expand_tilde(&config);
            let cfg = Config::read(&config_path)?;
            let keys = commands::handle_list(&cfg, &path.unwrap_or_default())?;
            println!("{}", serde_json::to_string_pretty(&keys)?);
        }

        Commands::Migrate {
            old,
            new,
            out,
            dry_run,
        } => {
            commands::handle_migrate(&old, &new, out.as_deref(), dry_run)?;
        }

        Commands::Diff { old, new } => {
            commands::handle_diff(&old, &new)?;
        }
    }

    Ok(())
}
