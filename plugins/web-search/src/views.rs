use crate::{error,html};
use scraper::{Html,Selector};
use serde_json::{json,Value};
use url::Url;

pub fn read(format:&str, body:&str, html_page:bool, limit:usize, answer:&Value)->Result<Value,Value> {
    let url=&answer["final_url"];
    let incomplete=answer["truncated"]!=false || answer["status"]==206;
    if format=="json" {
        if incomplete || body.chars().count()>limit { return Err(error("Incomplete or oversized JSON")); }
        let data:Value=serde_json::from_str(body).map_err(|_|error("Invalid JSON"))?;
        return Ok(json!({"status":"success","url":url,"content":data,"truncated":false}));
    }
    if !html_page {return Err(error("This format requires HTML"));}
    let doc=Html::parse_document(body);
    let parse=|s| Selector::parse(s).map_err(|_|error("Invalid document selector"));
    let page=Url::parse(url.as_str().unwrap_or("")).map_err(|_|error("Missing final URL"))?;
    let safe=|u:&Url|matches!(u.scheme(),"https"|"http") && u.username().is_empty() && u.password().is_none();
    let base=doc.select(&parse("base[href]")?).find_map(|e|page.join(e.attr("href")?).ok().filter(safe)).unwrap_or(page);
    let query=match format {
        "links"=>"a[href]", "images"=>"img[src]", "ids"=>"[id]", "classes"=>"[class]",
        "metadata"=>"title,meta[content]", "markdown"=>"h1,h2,h3,h4,h5,h6,p,li,pre",
        _=>return Err(error("Unsupported view")),
    };
    let mut items=Vec::new();
    let mut left=limit;
    let mut cut=false;
    for node in doc.select(&parse(query)?) {
        let tag=node.value().name();
        let item=match format {
            "links"|"images"=>{
                let link=format=="links";
                let Some(u)=node.attr(if link {"href"} else {"src"}).filter(|s|!s.trim().is_empty()).and_then(|s|base.join(s).ok()).filter(safe) else {continue};
                let label=if link {html::selected_text(node)} else {node.attr("alt").unwrap_or("").to_owned()};
                json!({"url":u.as_str(),"text":label})
            }
            "ids"=>json!(node.attr("id")),
            "classes"=>json!(node.attr("class").unwrap_or("").split_ascii_whitespace().collect::<Vec<_>>()),
            "metadata" if tag=="title"=>json!({"name":"title","value":html::selected_text(node)}),
            "metadata"=>json!({"name":node.attr("name").or_else(||node.attr("property")),"value":node.attr("content")}),
            _=>{
                if node.ancestors().filter_map(scraper::ElementRef::wrap).any(|n| matches!(n.value().name(),"li"|"pre"|"template")) {continue;}
                let t=html::selected_text(node);
                let prefix=match tag {"li"=>"- ".into(),"pre"=>"    ".into(),s if s.starts_with('h')=>format!("{} ","#".repeat((s.as_bytes()[1]-b'0') as usize)),_=>String::new()};
                Value::String(format!("{prefix}{t}"))
            }
        };
        let size=if format=="markdown" {
            item.as_str().unwrap_or("").chars().count()+if items.is_empty(){0}else{2}
        } else { item.to_string().chars().count() };
        if items.len()>=100 || size>left {cut=true;break;}
        left-=size;
        items.push(item);
    }
    let mut out=json!({"status":"success","url":url,"source_truncated":incomplete,"output_truncated":cut,"truncated":incomplete||cut});
    if format=="markdown" {
        out["content"]=json!(items.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n\n"));
    } else {out["items"]=Value::Array(items);}
    Ok(out)
}
