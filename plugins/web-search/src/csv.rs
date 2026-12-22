//! Bounded CSV records. Escaping and CRLF follow RFC 4180; never split a record.
use serde_json::{json, Value};

fn record(cells: impl Iterator<Item = String>) -> String {
    let cells: Vec<_> = cells.map(|cell| format!("\"{}\"", cell.replace('"', "\"\""))).collect();
    format!("{}\r\n", cells.join(","))
}

pub fn header_size(columns: &[&str]) -> usize { record(columns.iter().map(|name| (*name).to_owned())).chars().count() }

pub fn row_size(item: &Value, columns: &[&str]) -> usize { row(item, columns).chars().count() }

fn row(item: &Value, columns: &[&str]) -> String {
    record(columns.iter().map(|name| {
        let value = if item.is_object() { &item[*name] } else { item };
        value.as_str().unwrap_or("").to_owned()
    }))
}

pub fn render(items: &[Value], columns: &[&str], limit: usize, source_cut: bool, mut cut: bool, url: &Value) -> Value {
    let header = record(columns.iter().map(|name| (*name).to_owned()));
    let mut content = String::new();
    let mut used = header.chars().count();
    if used > limit { cut = true; } else {
        content.push_str(&header);
        for item in items {
            let line = row(item, columns);
            let size = line.chars().count();
            if size > limit - used { cut = true; break; }
            used += size;
            content.push_str(&line);
        }
    }
    json!({"status":"success","url":url,"content":content,
        "source_truncated":source_cut,"output_truncated":cut,"truncated":source_cut || cut})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_unicode_and_absent_cells_keep_their_columns() {
        let rows = json!([{"a":"हिंदी, \"yes\"\nnext","b":null}]);
        let out = render(rows.as_array().unwrap(), &["a", "b"], 100, false, false, &json!("https://example.org/"));
        assert_eq!(out["content"], "\"a\",\"b\"\r\n\"हिंदी, \"\"yes\"\"\nnext\",\"\"\r\n");
        assert_eq!(out["truncated"], false);
    }

    #[test]
    fn limits_include_header_and_never_emit_partial_records() {
        let rows = vec![json!("x"), json!("long")];
        let out = render(&rows, &["value"], 14, true, false, &Value::Null);
        assert_eq!(out["content"], "\"value\"\r\n\"x\"\r\n");
        assert_eq!(out["truncated"], true);
        assert_eq!(render(&rows, &["value"], 1, false, false, &Value::Null)["content"], "");
    }
}
