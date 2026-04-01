use serde_json::Value;

pub fn parse_value(input: &str) -> Value {
    let trimmed = input.trim();

    if trimmed == "null" {
        return Value::Null;
    }

    if trimmed == "true" {
        return Value::Bool(true);
    }

    if trimmed == "false" {
        return Value::Bool(false);
    }

    if let Ok(i) = trimmed.parse::<i64>() {
        return Value::Number(serde_json::Number::from(i));
    }

    if let Ok(f) = trimmed.parse::<f64>() {
        if let Some(n) = serde_json::Number::from_f64(f) {
            return Value::Number(n);
        }
    }

    Value::String(trimmed.to_string())
}
