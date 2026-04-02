use anyhow::{Context, Result};
use fs2::FileExt;
use serde_json::Value;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Config {
    pub path: PathBuf,
    pub value: Value,
    file: File,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PathSegment {
    Key(String),
    Index(usize),
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        #[allow(clippy::suspicious_open_options)]
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .open(path)
            .with_context(|| format!("Failed to open config file: {}", path.display()))?;

        file.lock_exclusive()
            .with_context(|| format!("Failed to lock config file: {}", path.display()))?;

        let content = if path.exists() {
            fs::read_to_string(path)
                .with_context(|| format!("Failed to read config file: {}", path.display()))?
        } else {
            String::new()
        };

        let value: Value = if content.trim().is_empty() {
            Value::Object(serde_json::Map::new())
        } else {
            serde_json::from_str(&content)
                .with_context(|| format!("Failed to parse JSON from: {}", path.display()))?
        };

        Ok(Config {
            path: path.to_path_buf(),
            value,
            file,
        })
    }

    pub fn save(&mut self) -> Result<()> {
        let content = serde_json::to_string_pretty(&self.value)?;

        let temp_path = self.path.with_extension("tmp");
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

        std::fs::rename(&temp_path, &self.path)
            .with_context(|| format!("Failed to rename temp file to: {}", self.path.display()))?;

        self.file
            .sync_all()
            .with_context(|| "Failed to sync config file")?;

        Ok(())
    }

    pub fn get(&self, path: &str) -> Result<Value> {
        let segments = Self::parse_path(path)?;
        let mut current = &self.value;

        for segment in segments {
            match segment {
                PathSegment::Key(key) => {
                    current = current
                        .get(&key)
                        .with_context(|| format!("Path not found: {}", path))?;
                }
                PathSegment::Index(idx) => {
                    let arr = current.as_array().with_context(|| {
                        format!("Expected array at index {}, got: {}", idx, path)
                    })?;
                    current = arr
                        .get(idx)
                        .with_context(|| format!("Index {} out of bounds for: {}", idx, path))?;
                }
            }
        }

        let cleaned = Self::clean_empty(current);
        Ok(cleaned)
    }

    pub fn set(&mut self, path: &str, new_value: Value) -> Result<Value> {
        let segments = Self::parse_path(path)?;

        if segments.is_empty() {
            anyhow::bail!("Path cannot be empty");
        }

        let old_value = match self.get(path) {
            Ok(v) => v.clone(),
            Err(_) => Value::Null,
        };

        let mut current = &mut self.value;
        for segment in segments.iter().take(segments.len() - 1) {
            match segment {
                PathSegment::Key(key) => {
                    let needs_create = current.get(key).is_none();
                    if needs_create {
                        if let Some(obj) = current.as_object_mut() {
                            obj.insert(key.clone(), Value::Object(serde_json::Map::new()));
                        }
                    }
                    current = current
                        .get_mut(key)
                        .with_context(|| format!("Path not found: {}", path))?;
                }
                PathSegment::Index(idx) => {
                    let arr = current.as_array_mut().with_context(|| {
                        format!("Expected array at index {}, got: {}", idx, path)
                    })?;
                    while arr.len() <= *idx {
                        arr.push(Value::Null);
                    }
                    current = arr
                        .get_mut(*idx)
                        .with_context(|| format!("Index {} out of bounds for: {}", idx, path))?;
                }
            }
        }

        match segments.last().unwrap() {
            PathSegment::Key(key) => {
                if let Some(obj) = current.as_object_mut() {
                    obj.insert(key.clone(), new_value);
                } else {
                    anyhow::bail!("Cannot set value: parent is not an object");
                }
            }
            PathSegment::Index(idx) => {
                let arr = current
                    .as_array_mut()
                    .with_context(|| format!("Expected array at path segment, got: {}", path))?;
                while arr.len() <= *idx {
                    arr.push(Value::Null);
                }
                arr[*idx] = new_value;
            }
        }

        Ok(old_value)
    }

    pub fn list(&self, path: &str) -> Result<Vec<String>> {
        let segments = Self::parse_path(path)?;

        let current = if segments.is_empty() {
            &self.value
        } else {
            let mut c = &self.value;
            for segment in segments {
                match segment {
                    PathSegment::Key(key) => {
                        c = c
                            .get(&key)
                            .with_context(|| format!("Path not found: {}", path))?;
                    }
                    PathSegment::Index(idx) => {
                        let arr = c.as_array().with_context(|| {
                            format!("Expected array at index {}, got: {}", idx, path)
                        })?;
                        c = arr.get(idx).with_context(|| {
                            format!("Index {} out of bounds for: {}", idx, path)
                        })?;
                    }
                }
            }
            c
        };

        if let Some(obj) = current.as_object() {
            let mut result = Vec::new();
            Self::collect_keys(obj, "", &mut result);
            Ok(result)
        } else if let Some(arr) = current.as_array() {
            Ok(arr.iter().enumerate().map(|(i, _)| i.to_string()).collect())
        } else {
            anyhow::bail!("Cannot list: path is not an object or array");
        }
    }

    pub fn validate_path(path: &str) -> Result<()> {
        if path.contains("..") {
            anyhow::bail!("Path traversal not allowed: {}", path);
        }
        if path.starts_with('.') && path != "." && !path.starts_with("./") {
            anyhow::bail!("Invalid path: {}", path);
        }
        Ok(())
    }

    fn parse_path(path: &str) -> Result<Vec<PathSegment>> {
        Self::validate_path(path)?;

        let mut segments = Vec::new();
        let mut chars = path.chars().peekable();

        while let Some(c) = chars.next() {
            if c == '.' {
                continue;
            }

            if c == '[' {
                let mut index_str = String::new();
                for c in chars.by_ref() {
                    if c == ']' {
                        break;
                    }
                    index_str.push(c);
                }
                let idx: usize = index_str
                    .parse()
                    .with_context(|| format!("Invalid array index: {}", index_str))?;
                segments.push(PathSegment::Index(idx));
                continue;
            }

            let mut key = String::from(c);
            while let Some(&c) = chars.peek() {
                if c == '.' || c == '[' {
                    break;
                }
                key.push(chars.next().unwrap());
            }

            if !key.is_empty() {
                segments.push(PathSegment::Key(key));
            }
        }

        Ok(segments)
    }

    fn is_empty_or_null(value: &Value) -> bool {
        match value {
            Value::Null => true,
            Value::String(s) => s.is_empty(),
            Value::Object(map) => map.values().all(Self::is_empty_or_null),
            Value::Array(arr) => arr.iter().all(Self::is_empty_or_null),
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
                    .map(Self::clean_empty)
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

impl Drop for Config {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}
