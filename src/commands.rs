use crate::config::merge_values;
use crate::config::Config;
use crate::value::parse_value;
use anyhow::{Context, Result};
use similar::TextDiff;
use std::fs::File;
use std::io::Write;
use std::path::Path;

pub fn handle_get(config: &Config, path: Option<&str>) -> Result<serde_json::Value> {
    match path {
        Some(p) => config.get(p),
        None => config.get_root(),
    }
}

pub fn handle_set(
    config: &mut Config,
    path: &str,
    value_str: &str,
    dry_run: bool,
    config_path: &Path,
) -> Result<Option<serde_json::Value>> {
    let new_value = parse_value(value_str);
    let old_value = config.set(path, new_value)?;

    if dry_run {
        println!("Dry run - would change: {}", path);
        println!("Old value: {}", serde_json::to_string_pretty(&old_value)?);
        Ok(None)
    } else {
        config.save()?;
        println!("Set {} in {}", path, config_path.display());
        Ok(Some(old_value))
    }
}

pub fn handle_migrate(
    old_path: &Path,
    new_path: &Path,
    out_path: Option<&Path>,
    dry_run: bool,
) -> Result<()> {
    if old_path == new_path {
        anyhow::bail!("old and new config paths must be different");
    }

    let old_config = Config::load(old_path)?;
    let new_config = Config::load(new_path)?;

    let mut merged_value = new_config.value.clone();
    merge_values(&old_config.value, &mut merged_value);

    if dry_run {
        println!(
            "Dry run — would write merged config to: {}",
            out_path
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "(not specified)".to_string())
        );
        println!("{}", serde_json::to_string_pretty(&merged_value)?);
    } else {
        let out = out_path
            .ok_or_else(|| anyhow::anyhow!("--out is required when not in dry-run mode"))?;
        let content = serde_json::to_string_pretty(&merged_value)?;
        let temp_path = out.with_extension("tmp");
        {
            let mut temp_file =
                File::create(&temp_path).with_context(|| "Failed to create temp file")?;
            temp_file
                .write_all(content.as_bytes())
                .with_context(|| "Failed to write to temp file")?;
            temp_file
                .sync_all()
                .with_context(|| "Failed to sync temp file")?;
        }
        std::fs::rename(&temp_path, out)
            .with_context(|| format!("Failed to rename temp file to: {}", out.display()))?;
        println!("Migrated config written to {}", out.display());
    }

    Ok(())
}

pub fn handle_list(config: &Config, path: &str) -> Result<Vec<String>> {
    config.list(path)
}

pub fn handle_diff(old_path: &Path, new_path: &Path) -> Result<()> {
    if old_path == new_path {
        anyhow::bail!("old and new paths must be different");
    }

    let old_config = Config::load(old_path)?;
    let new_config = Config::load(new_path)?;

    let old_str = serde_json::to_string_pretty(&old_config.value)?;
    let new_str = serde_json::to_string_pretty(&new_config.value)?;

    let diff = TextDiff::from_lines(&old_str, &new_str);
    let unified = diff
        .unified_diff()
        .context_radius(3)
        .header(
            &old_path.display().to_string(),
            &new_path.display().to_string(),
        )
        .to_string();

    if unified.is_empty() {
        return Ok(());
    }

    println!("{}", unified);
    Ok(())
}
