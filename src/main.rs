mod commands;
mod config;
mod value;

use anyhow::Result;
use clap::{Parser, Subcommand};
use config::Config;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "nanoconf")]
#[command(about = "Nanobot configuration CLI tool", long_about = None)]
#[command(version = env!("CARGO_PKG_VERSION"))]
struct Cli {
    #[arg(short, long, default_value = "~/.nanobot/config.json")]
    config: PathBuf,

    #[arg(short, long)]
    dry_run: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Get { path: String },
    Set { path: String, value: String },
    List { path: Option<String> },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let config_path = if cli.config.starts_with("~") {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home).join(cli.config.strip_prefix("~/").unwrap())
    } else {
        cli.config
    };

    let mut config = Config::load(&config_path)?;

    match cli.command {
        Commands::Get { path } => {
            let value = commands::handle_get(&config, &path)?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }

        Commands::Set { path, value } => {
            commands::handle_set(
                &mut config,
                &path,
                &value,
                cli.dry_run,
                config_path.as_path(),
            )?;
        }

        Commands::List { path } => {
            let keys = commands::handle_list(&config, &path.unwrap_or_default())?;
            println!("{}", serde_json::to_string_pretty(&keys)?);
        }
    }

    Ok(())
}
