use crate::{error, html};
use scraper::{Html, Selector};
use serde_json::{json, Value};

pub struct Selection<'a> {
    selector: Option<Selector>,
    attribute: Option<&'a str>,
    markup: bool,
    pub format: &'a str,
}

fn option<'a>(args: &'a Value, name: &str) -> Result<Option<&'a str>, Value> {
    let Some(value) = args.get(name) else { return Ok(None) };
    let text = value.as_str().unwrap_or("").trim();
    if text.is_empty() || text.len() > 512 {
        return Err(error(format!("{name} must contain 1 to 512 bytes of text")));
    }
    Ok(Some(text))
}

impl<'a> Selection<'a> {
    pub fn parse(args: &'a Value) -> Result<Self, Value> {
        let format = option(args, "format")?.unwrap_or("text");
        let markup = match format {
            "text" => false,
            "html" => true,
            "json" | "markdown" | "links" | "images" | "ids" | "classes" | "metadata" => false,
            _ => return Err(error("Unsupported page format")),
        };
        let selector = option(args, "selector")?
            .map(|s| Selector::parse(s).map_err(|_| error("Invalid or unsupported CSS selector")))
            .transpose()?;
        let attribute = option(args, "attribute")?;
        if attribute.is_some() && (selector.is_none() || markup) {
            return Err(error("attribute requires a selector and text format"));
        }
        if !matches!(format,"html"|"text") && (selector.is_some() || attribute.is_some()) {
            return Err(error("Use selector or attribute with text or html"));
        }
        Ok(Self { selector, attribute, markup, format })
    }

    pub fn requires_html(&self) -> bool {
        self.markup || self.selector.is_some()
    }

    pub fn extract(&self, source: &str, limit: usize, incomplete: bool, url: &Value) -> Value {
        let mut left = limit;
        let mut items = Vec::new();
        let mut cut = false;
        if let Some(selector) = &self.selector {
            let dom = Html::parse_document(source);
            for element in dom.select(selector) {
                if items.len() == 100 || left == 0 {
                    cut = true;
                    break;
                }
                let value = if let Some(attr) = self.attribute {
                    let Some(value) = element.attr(attr) else {
                        items.push(Value::Null);
                        continue;
                    };
                    value.to_owned()
                } else if self.markup {
                    element.html()
                } else {
                    html::selected_text(element)
                };
                let piece: String = value.chars().take(left).collect();
                left -= piece.chars().count();
                cut = piece.len() < value.len();
                items.push(Value::String(piece));
                if cut { break; }
            }
        } else {
            let piece: String = source.chars().take(limit).collect();
            cut = piece.len() < source.len();
            items.push(Value::String(piece));
        }
        json!({
            "status": "success", "url": url, "items": items,
            "source_truncated": incomplete, "output_truncated": cut,
            "truncated": cut || incomplete
        })
    }
}