use anyhow::{Context, Result};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

pub struct Config {
    pub path: PathBuf,
    pub value: Value,
}

impl Config {
    pub fn load(path: &PathBuf) -> Result<Self> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {}", path.display()))?;

        let value: Value = serde_json::from_str(&content)
            .with_context(|| format!("Failed to parse JSON from: {}", path.display()))?;

        Ok(Config {
            path: path.clone(),
            value,
        })
    }

    pub fn save(&self) -> Result<()> {
        let content = serde_json::to_string_pretty(&self.value)?;
        fs::write(&self.path, content)
            .with_context(|| format!("Failed to write config file: {}", self.path.display()))?;
        Ok(())
    }

    pub fn get(&self, path: &str) -> Result<Value> {
        let keys: Vec<&str> = path.split('.').collect();
        let mut current = &self.value;

        for key in keys {
            current = current
                .get(key)
                .with_context(|| format!("Path not found: {}", path))?;
        }

        let cleaned = Self::clean_empty(current);
        Ok(cleaned)
    }

    fn is_empty_or_null(value: &Value) -> bool {
        match value {
            Value::Null => true,
            Value::String(s) => s.is_empty(),
            Value::Object(map) => map.values().all(|v| Self::is_empty_or_null(v)),
            Value::Array(arr) => arr.iter().all(|v| Self::is_empty_or_null(v)),
            _ => false,
        }
    }

    fn clean_empty(value: &Value) -> Value {
        match value {
            Value::Object(map) => {
                let filtered: serde_json::Map<String, Value> = map
                    .iter()
                    .filter_map(|(k, v)| {
                        let cleaned = Self::clean_empty(v);
                        if Self::is_empty_or_null(&cleaned) {
                            None
                        } else {
                            Some((k.clone(), cleaned))
                        }
                    })
                    .collect();
                if filtered.is_empty() {
                    Value::Null
                } else {
                    Value::Object(filtered)
                }
            }
            Value::Array(arr) => {
                let filtered: Vec<Value> = arr
                    .iter()
                    .map(|v| Self::clean_empty(v))
                    .filter(|v| !Self::is_empty_or_null(v))
                    .collect();
                if filtered.is_empty() {
                    Value::Null
                } else {
                    Value::Array(filtered)
                }
            }
            _ => value.clone(),
        }
    }

    pub fn set(&mut self, path: &str, new_value: Value) -> Result<Value> {
        let keys: Vec<&str> = path.split('.').collect();

        let old_value = {
            let mut current = &self.value;
            for key in &keys {
                current = current
                    .get(*key)
                    .with_context(|| format!("Path not found: {}", path))?;
            }
            current.clone()
        };

        let mut current = &mut self.value;
        for key in keys.iter().take(keys.len() - 1) {
            current = current
                .get_mut(*key)
                .with_context(|| format!("Path not found: {}", path))?;
        }

        let last_key = keys.last().unwrap();
        if let Some(obj) = current.as_object_mut() {
            obj.insert(last_key.to_string(), new_value);
        } else {
            anyhow::bail!("Cannot set value: parent is not an object");
        }

        Ok(old_value)
    }

    pub fn list(&self, path: &str) -> Result<Vec<String>> {
        let keys: Vec<&str> = path.split('.').filter(|s| !s.is_empty()).collect();

        let current = if keys.is_empty() {
            &self.value
        } else {
            let mut c = &self.value;
            for key in &keys {
                c = c
                    .get(*key)
                    .with_context(|| format!("Path not found: {}", path))?;
            }
            c
        };

        if let Some(obj) = current.as_object() {
            let mut result = Vec::new();
            Self::collect_keys(obj, "", &mut result);
            Ok(result)
        } else if current.is_array() {
            Ok(current
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(i, _)| i.to_string())
                .collect())
        } else {
            anyhow::bail!("Cannot list: path is not an object or array");
        }
    }

    fn collect_keys(obj: &serde_json::Map<String, Value>, prefix: &str, result: &mut Vec<String>) {
        let mut keys: Vec<_> = obj.keys().collect();
        keys.sort();

        for key in keys {
            let full_key = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{}.{}", prefix, key)
            };
            result.push(full_key.clone());

            if let Some(Value::Object(nested)) = obj.get(key) {
                Self::collect_keys(nested, &full_key, result);
            }
        }
    }
}
