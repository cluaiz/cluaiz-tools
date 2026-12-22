use crate::{error, html};
use scraper::{Html, Selector};
use serde_json::{json, Value};

pub struct Selection<'a> {
    selector: Option<Selector>,
    attribute: Option<&'a str>,
    markup: bool,
    fields: Vec<(&'a str, Selector, Option<&'a str>)>,
    exclude: Option<Selector>,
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
            "csv" | "json" | "markdown" | "links" | "images" | "ids" | "classes" | "metadata" => false,
            _ => return Err(error("Unsupported page format")),
        };
        let selector = option(args, "selector")?
            .map(|s| Selector::parse(s).map_err(|_| error("Invalid or unsupported CSS selector")))
            .transpose()?;
        let attribute = option(args, "attribute")?;
        if attribute.is_some() && (selector.is_none() || markup) {
            return Err(error("attribute requires a selector and text format"));
        }
        if !matches!(format,"html"|"text"|"csv") && (selector.is_some() || attribute.is_some()) {
            return Err(error("Use selector or attribute with text or html"));
        }
        let exclude=option(args,"exclude")?.map(|s|Selector::parse(s).map_err(|_| error("Invalid exclude selector"))).transpose()?;
        let mut fields=Vec::new();
        if let Some(raw)=args.get("fields") {
            let map=raw.as_object().filter(|m|(1..=12).contains(&m.len())).ok_or_else(||error("Use 1 to 12 row fields"))?;
            for (name,field) in map {
                if name.is_empty() || name.len()>64 || !field.as_object().is_some_and(|m|m.keys().all(|k|matches!(k.as_str(),"selector"|"attribute"))) {
                    return Err(error("Expected a field name and a selector with optional attribute"));
                }
                let css=option(field,"selector")?.ok_or_else(||error("Missing field selector"))?;
                let css=Selector::parse(css).map_err(|_|error("Invalid field selector"))?;
                fields.push((name.as_str(),css,option(field,"attribute")?));
            }
        }
        if (!fields.is_empty() || exclude.is_some()) && (selector.is_none() || !matches!(format,"text"|"csv") || attribute.is_some()) {
            return Err(error("Use fields or exclude with a row selector and text format"));
        }
        if format == "csv" && selector.is_none() { return Err(error("CSV requires a row selector")); }
        Ok(Self { selector, attribute, markup, format, fields, exclude })
    }

    pub fn requires_html(&self) -> bool {
        self.markup || self.selector.is_some()
    }

    pub fn extract(&self, source: &str, limit: usize, incomplete: bool, url: &Value) -> Value {
        let columns: Vec<_> = if self.fields.is_empty() { vec!["value"] } else { self.fields.iter().map(|(name, _, _)| *name).collect() };
        let csv = self.format == "csv";
        let mut left = if csv { limit.saturating_sub(crate::csv::header_size(&columns)) } else { limit };
        let mut items = Vec::new();
        let mut cut = false;
        if let Some(selector) = &self.selector {
            let dom = Html::parse_document(source);
            let excluded=|el:scraper::ElementRef<'_>| self.exclude.as_ref().is_some_and(|css|
                css.matches(&el) || el.ancestors().filter_map(scraper::ElementRef::wrap).any(|p|css.matches(&p)));
            for element in dom.select(selector) {
                if excluded(element) {continue;}
                if items.len() == 100 || left == 0 {
                    cut = true;
                    break;
                }
                if !self.fields.is_empty() {
                    let mut row=json!({});
                    for (name,css,attribute) in &self.fields {
                        let found=element.select(css).find(|e| !excluded(*e));
                        row[*name]=match (found,attribute) {
                            (Some(e),Some(attr))=>json!(e.attr(attr)),
                            (Some(e),None)=>json!(html::filtered_text(e,self.exclude.as_ref())),
                            _=>Value::Null,
                        };
                    }
                    let cost=if csv { crate::csv::row_size(&row, &columns) } else { row.to_string().chars().count() };
                    if cost>left {cut=true;break;}
                    left-=cost;
                    items.push(row);
                    continue;
                }
                let value = if let Some(attr) = self.attribute {
                    let Some(value) = element.attr(attr) else {
                        if csv {
                            let cost = crate::csv::row_size(&Value::Null, &columns);
                            if cost > left { cut = true; break; }
                            left -= cost;
                        }
                        items.push(Value::Null);
                        continue;
                    };
                    value.to_owned()
                } else if self.markup {
                    element.html()
                } else {
                    html::filtered_text(element,self.exclude.as_ref())
                };
                if csv {
                    let item = Value::String(value);
                    let cost = crate::csv::row_size(&item, &columns);
                    if cost > left { cut = true; break; }
                    left -= cost; items.push(item); continue;
                }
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
        if self.format == "csv" {
            return crate::csv::render(&items, &columns, limit, incomplete, cut, url);
        }
        json!({
            "status": "success", "url": url, "items": items,
            "source_truncated": incomplete, "output_truncated": cut,
            "truncated": cut || incomplete
        })
    }
}