use anyhow::{Context, Result};
use fs2::FileExt;
use serde_json::Value;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::mem;
use std::path::{Path, PathBuf};

pub struct Config {
    pub path: PathBuf,
    pub value: Value,
    pub file: Option<File>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PathSegment {
    Key(String),
    Index(usize),
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let lock_path = Self::lock_path(path);
        let lock_file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)
            .with_context(|| format!("Failed to open lock file: {}", lock_path.display()))?;

        lock_file
            .lock_exclusive()
            .with_context(|| format!("Failed to lock config file: {}", path.display()))?;

        let value = Self::read_value(path, false)?;

        Ok(Config {
            path: path.to_path_buf(),
            value,
            file: Some(lock_file),
        })
    }

    pub fn read(path: &Path) -> Result<Self> {
        Self::read_with_mode(path, false)
    }

    pub fn read_existing(path: &Path) -> Result<Self> {
        Self::read_with_mode(path, true)
    }

    fn read_with_mode(path: &Path, require_existing: bool) -> Result<Self> {
        Ok(Config {
            path: path.to_path_buf(),
            value: Self::read_value(path, require_existing)?,
            file: None,
        })
    }

    fn read_value(path: &Path, require_existing: bool) -> Result<Value> {
        if !path.exists() {
            if require_existing {
                anyhow::bail!("Config file does not exist: {}", path.display());
            }
            return Ok(Value::Object(serde_json::Map::new()));
        }

        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {}", path.display()))?;
        if content.trim().is_empty() {
            Ok(Value::Object(serde_json::Map::new()))
        } else {
            serde_json::from_str(&content)
                .with_context(|| format!("Failed to parse JSON from: {}", path.display()))
        }
    }

    fn lock_path(path: &Path) -> PathBuf {
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("config");
        path.with_file_name(format!("{}.lock", file_name))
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

    pub fn get_root(&self) -> Result<Value> {
        Ok(Self::clean_empty(&self.value))
    }

    pub fn set(&mut self, path: &str, new_value: Value) -> Result<Value> {
        let segments = Self::parse_path(path)?;

        if segments.is_empty() {
            anyhow::bail!("cannot set root path");
        }

        let mut current = &mut self.value;
        for (i, segment) in segments.iter().take(segments.len() - 1).enumerate() {
            let next_segment = &segments[i + 1];
            match segment {
                PathSegment::Key(key) => {
                    if current.get(key).is_none() {
                        if let Some(obj) = current.as_object_mut() {
                            obj.insert(key.clone(), Self::empty_container_for(next_segment));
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
                    if arr[*idx].is_null() {
                        arr[*idx] = Self::empty_container_for(next_segment);
                    }
                    current = arr
                        .get_mut(*idx)
                        .with_context(|| format!("Index {} out of bounds for: {}", idx, path))?;
                }
            }
        }

        let old_value = match segments.last().unwrap() {
            PathSegment::Key(key) => {
                if let Some(obj) = current.as_object_mut() {
                    obj.insert(key.clone(), new_value).unwrap_or(Value::Null)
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
                mem::replace(&mut arr[*idx], new_value)
            }
        };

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
        if path.starts_with('.') {
            anyhow::bail!("Path cannot start with '.': {}", path);
        }
        Ok(())
    }

    fn parse_path(path: &str) -> Result<Vec<PathSegment>> {
        Self::validate_path(path)?;

        let mut segments = Vec::new();
        let mut chars = path.char_indices().peekable();
        let mut key_start: Option<usize> = None;

        while let Some((i, c)) = chars.next() {
            match c {
                '.' => {
                    if let Some(start) = key_start.take() {
                        segments.push(PathSegment::Key(path[start..i].to_string()));
                    }
                }
                '[' => {
                    if let Some(start) = key_start.take() {
                        segments.push(PathSegment::Key(path[start..i].to_string()));
                    }
                    let mut index_str = String::new();
                    for (_, c) in chars.by_ref() {
                        if c == ']' {
                            break;
                        }
                        index_str.push(c);
                    }
                    let idx: usize = index_str
                        .parse()
                        .with_context(|| format!("Invalid array index: {}", index_str))?;
                    segments.push(PathSegment::Index(idx));
                }
                _ => {
                    key_start.get_or_insert(i);
                }
            }
        }

        if let Some(start) = key_start {
            segments.push(PathSegment::Key(path[start..].to_string()));
        }

        Ok(segments)
    }

    fn empty_container_for(segment: &PathSegment) -> Value {
        match segment {
            PathSegment::Key(_) => Value::Object(serde_json::Map::new()),
            PathSegment::Index(_) => Value::Array(Vec::new()),
        }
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
                Value::Object(filtered)
            }
            Value::Array(arr) => {
                let filtered: Vec<Value> = arr
                    .iter()
                    .map(Self::clean_empty)
                    .filter(|v| !Self::is_empty_or_null(v))
                    .collect();
                Value::Array(filtered)
            }
            _ => value.clone(),
        }
    }

    fn collect_keys(obj: &serde_json::Map<String, Value>, prefix: &str, result: &mut Vec<String>) {
        let mut keys: Vec<&str> = obj.keys().map(|s| s.as_str()).collect();
        keys.sort();

        for key in keys {
            let full_key = if prefix.is_empty() {
                key.to_string()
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

pub(crate) fn merge_values(old: &Value, new: &mut Value) {
    if let Value::Object(old_map) = old {
        if let Value::Object(new_map) = new {
            for (key, old_val) in old_map {
                if let Some(new_val) = new_map.get_mut(key) {
                    merge_values(old_val, new_val);
                }
            }
            return;
        }
    }
    *new = old.clone();
}

impl Drop for Config {
    fn drop(&mut self) {
        if let Some(ref file) = self.file {
            let _ = file.unlock();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn make_config(value: Value) -> Config {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let file = tmp.as_file().try_clone().unwrap();
        let path = tmp.path().to_path_buf();
        Config {
            path,
            value,
            file: Some(file),
        }
    }

    #[test]
    fn validate_path_rejects_double_dots() {
        assert!(Config::validate_path("foo..bar").is_err());
    }

    #[test]
    fn validate_path_rejects_leading_dot() {
        assert!(Config::validate_path(".foo").is_err());
        assert!(Config::validate_path("./foo").is_err());
    }

    #[test]
    fn validate_path_allows_normal_paths() {
        assert!(Config::validate_path("foo.bar").is_ok());
        assert!(Config::validate_path("agents.defaults.model").is_ok());
        assert!(Config::validate_path("").is_ok());
    }

    #[test]
    fn parse_path_simple_key() {
        let segs = Config::parse_path("foo").unwrap();
        assert_eq!(segs, vec![PathSegment::Key("foo".into())]);
    }

    #[test]
    fn parse_path_dotted_keys() {
        let segs = Config::parse_path("a.b.c").unwrap();
        assert_eq!(
            segs,
            vec![
                PathSegment::Key("a".into()),
                PathSegment::Key("b".into()),
                PathSegment::Key("c".into()),
            ]
        );
    }

    #[test]
    fn parse_path_array_index() {
        let segs = Config::parse_path("arr[0]").unwrap();
        assert_eq!(
            segs,
            vec![PathSegment::Key("arr".into()), PathSegment::Index(0),]
        );
    }

    #[test]
    fn parse_path_nested_array() {
        let segs = Config::parse_path("foo.bar[2].baz").unwrap();
        assert_eq!(
            segs,
            vec![
                PathSegment::Key("foo".into()),
                PathSegment::Key("bar".into()),
                PathSegment::Index(2),
                PathSegment::Key("baz".into()),
            ]
        );
    }

    #[test]
    fn parse_path_empty() {
        let segs = Config::parse_path("").unwrap();
        assert!(segs.is_empty());
    }

    #[test]
    fn is_empty_or_null_detects_null() {
        assert!(Config::is_empty_or_null(&Value::Null));
    }

    #[test]
    fn is_empty_or_null_detects_empty_string() {
        assert!(Config::is_empty_or_null(&Value::String("".into())));
    }

    #[test]
    fn is_empty_or_null_detects_empty_object() {
        assert!(Config::is_empty_or_null(&json!({})));
    }

    #[test]
    fn is_empty_or_null_detects_empty_array() {
        assert!(Config::is_empty_or_null(&json!([])));
    }

    #[test]
    fn is_empty_or_null_rejects_nonempty() {
        assert!(!Config::is_empty_or_null(&json!(42)));
        assert!(!Config::is_empty_or_null(&json!("hello")));
        assert!(!Config::is_empty_or_null(&json!({"a": 1})));
    }

    #[test]
    fn clean_empty_removes_empty_strings() {
        let input = json!({"a": "", "b": "hello"});
        let out = Config::clean_empty(&input);
        assert_eq!(out, json!({"b": "hello"}));
    }

    #[test]
    fn clean_empty_removes_null_values() {
        let input = json!({"a": null, "b": 1});
        let out = Config::clean_empty(&input);
        assert_eq!(out, json!({"b": 1}));
    }

    #[test]
    fn clean_empty_removes_empty_object_values() {
        let input = json!({"a": {}});
        let out = Config::clean_empty(&input);
        // Empty objects are preserved (no longer collapsed to null)
        assert_eq!(out, json!({}));
    }

    #[test]
    fn clean_empty_recursively_cleans() {
        let input = json!({"a": {"b": "", "c": 1}, "d": [null, 2]});
        let out = Config::clean_empty(&input);
        assert_eq!(out, json!({"a": {"c": 1}, "d": [2]}));
    }

    #[test]
    fn get_retrieves_by_path() {
        let cfg = make_config(json!({"agents": {"model": "gpt"}}));
        let val = cfg.get("agents.model").unwrap();
        assert_eq!(val, json!("gpt"));
    }

    #[test]
    fn get_cleans_empty_values() {
        let cfg = make_config(json!({"a": "", "b": "hello"}));
        let val = cfg.get("").unwrap();
        assert_eq!(val, json!({"b": "hello"}));
    }

    #[test]
    fn get_returns_null_path_errors() {
        let cfg = make_config(json!({"a": 1}));
        assert!(cfg.get("nonexistent").is_err());
    }

    #[test]
    fn set_modifies_value() {
        let mut cfg = make_config(json!({"a": "old"}));
        let old = cfg.set("a", json!("new")).unwrap();
        assert_eq!(old, json!("old"));
        assert_eq!(cfg.value, json!({"a": "new"}));
    }

    #[test]
    fn set_autocreates_intermediate_keys() {
        let mut cfg = make_config(json!({"a": {}}));
        let old = cfg.set("a.b.c", json!(42)).unwrap();
        assert_eq!(old, Value::Null);
        assert_eq!(cfg.value, json!({"a": {"b": {"c": 42}}}));
    }

    #[test]
    fn list_root_keys() {
        let cfg = make_config(json!({"b": 1, "a": 2}));
        let keys = cfg.list("").unwrap();
        assert_eq!(keys, vec!["a", "b"]);
    }

    #[test]
    fn list_nested_keys() {
        let cfg = make_config(json!({"x": {"y": {"z": 1}}}));
        let keys = cfg.list("").unwrap();
        assert_eq!(keys, vec!["x", "x.y", "x.y.z"]);
    }

    #[test]
    fn collect_keys_sorted() {
        let mut result = Vec::new();
        let obj: serde_json::Map<String, Value> =
            [("z".to_string(), json!(1)), ("a".to_string(), json!(2))]
                .iter()
                .cloned()
                .collect();
        Config::collect_keys(&obj, "", &mut result);
        assert_eq!(result, vec!["a", "z"]);
    }

    #[test]
    fn merge_values_copies_scalar() {
        let mut new = json!({"key": "new_val"});
        let old = json!({"key": "old_val"});
        merge_values(&old, &mut new);
        assert_eq!(new, json!({"key": "old_val"}));
    }

    #[test]
    fn merge_values_copies_nested() {
        let mut new = json!({"a": {"b": "new"}});
        let old = json!({"a": {"b": "old"}});
        merge_values(&old, &mut new);
        assert_eq!(new, json!({"a": {"b": "old"}}));
    }

    #[test]
    fn merge_values_preserves_new_only_keys() {
        let mut new = json!({"a": 1, "b": 2});
        let old = json!({"a": 10});
        merge_values(&old, &mut new);
        assert_eq!(new, json!({"a": 10, "b": 2}));
    }

    #[test]
    fn merge_values_ignores_old_only_keys() {
        let mut new = json!({"x": 1});
        let old = json!({"x": 10, "y": 20});
        merge_values(&old, &mut new);
        assert_eq!(new, json!({"x": 10}));
    }

    #[test]
    fn merge_values_deeply_nested() {
        let mut new = json!({"a": {"b": {"c": "new_c", "d": "keep"}}});
        let old = json!({"a": {"b": {"c": "old_c"}}});
        merge_values(&old, &mut new);
        assert_eq!(new, json!({"a": {"b": {"c": "old_c", "d": "keep"}}}));
    }

    #[test]
    fn merge_values_replaces_array() {
        let mut new = json!({"items": [3, 4]});
        let old = json!({"items": [1, 2]});
        merge_values(&old, &mut new);
        assert_eq!(new, json!({"items": [1, 2]}));
    }

    #[test]
    fn merge_values_replaces_null_with_object() {
        let mut new = json!({"key": null});
        let old = json!({"key": {"nested": true}});
        merge_values(&old, &mut new);
        assert_eq!(new, json!({"key": {"nested": true}}));
    }
}
