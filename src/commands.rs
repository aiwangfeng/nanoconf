use crate::config::Config;
use crate::value::parse_value;
use anyhow::Result;
use serde_json::Value;
use std::path::PathBuf;

pub fn handle_get(config: &Config, path: &str) -> Result<Value> {
    config.get(path)
}

pub fn handle_set(
    config: &mut Config,
    path: &str,
    value_str: &str,
    dry_run: bool,
    config_path: &PathBuf,
) -> Result<Option<Value>> {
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

pub fn handle_list(config: &Config, path: &str) -> Result<Vec<String>> {
    config.list(path)
}
