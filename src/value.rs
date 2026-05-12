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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_null() {
        assert_eq!(parse_value("null"), Value::Null);
    }

    #[test]
    fn parse_bool() {
        assert_eq!(parse_value("true"), Value::Bool(true));
        assert_eq!(parse_value("false"), Value::Bool(false));
    }

    #[test]
    fn parse_integer() {
        assert_eq!(parse_value("42"), json!(42));
        assert_eq!(parse_value("0"), json!(0));
        assert_eq!(parse_value("-1"), json!(-1));
    }

    #[test]
    fn parse_float() {
        assert_eq!(parse_value("2.71"), json!(2.71));
        assert_eq!(parse_value("0.5"), json!(0.5));
    }

    #[test]
    fn parse_string() {
        assert_eq!(parse_value("hello"), Value::String("hello".to_string()));
        assert_eq!(
            parse_value("hello world"),
            Value::String("hello world".to_string())
        );
    }

    #[test]
    fn parse_whitespace_insensitive() {
        assert_eq!(parse_value("  true  "), Value::Bool(true));
        assert_eq!(parse_value("  42  "), json!(42));
    }
}
