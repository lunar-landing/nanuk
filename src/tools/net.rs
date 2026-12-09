//! 网络工具五件套（对齐 core/tool/impl/internet + search）：
//! web_fetch / http_request / baidu_search / bing_search / google_search / duckduckgo_search / tavily_search。
//! 搜索为免费 scraping（与 Java 同款策略：伪装 UA + 摘要正则）；tavily 走官方 API。

use async_trait::async_trait;
use regex::Regex;
use serde_json::{json, Map, Value};

use super::{arg_i64, arg_str, FunctionTool, Parameter};

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36";

fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(UA)
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap_or_default()
}

// ───────────────────────── web_fetch ─────────────────────────

pub struct WebFetchTool;

#[async_trait]
impl FunctionTool for WebFetchTool {
    fn name(&self) -> &str {
        "web_fetch"
    }
    fn description(&self) -> &str {
        "抓取指定URL的网页内容。用于阅读在线文档、获取网页信息。返回网页标题与正文纯文本（保留段落）。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("url", "要抓取的网页URL", "string", true),
            Parameter::new("max_length", "返回内容的最大字符数，默认10000", "number", false),
        ]
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(url) = arg_str(args, "url") else {
            return "错误：url 参数不能为空".into();
        };
        let max_length = arg_i64(args, "max_length").unwrap_or(10_000) as usize;
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        let resp = match client.get(&url).header("User-Agent", UA).send().await {
            Ok(r) => r,
            Err(e) => return format!("错误：抓取失败 - {}", e),
        };
        if !resp.status().is_success() {
            return format!("错误：HTTP {}", resp.status().as_u16());
        }
        // 编码：优先响应头 charset，回退 meta 探测，默认 UTF-8
        let raw = match resp.bytes().await {
            Ok(b) => b,
            Err(e) => return format!("错误：读取响应失败 - {}", e),
        };
        let html = decode_html(&raw);
        let title = extract_tag(&html, "title").unwrap_or_default();
        // 正文区域优先级 article > main > body（对齐 WebFetchTool）
        let region = extract_region(&html, "article")
            .or_else(|| extract_region(&html, "main"))
            .or_else(|| extract_region(&html, "body"))
            .unwrap_or_else(|| html.clone());
        let mut text = html_to_text(&region);
        // SPA 空壳兜底：正文 <80 字符时 description > keywords > title
        if text.chars().count() < 80 {
            let meta = extract_meta(&html, "description")
                .or_else(|| extract_meta(&html, "keywords"))
                .unwrap_or_default();
            if !meta.is_empty() || !title.is_empty() {
                text = format!("{}{}", if meta.is_empty() { String::new() } else { format!("{}\n", meta) }, title);
                text.push_str("\n\n（提示：该页面可能为单页应用，正文由 JS 渲染，以上为元信息兜底）");
            }
        }
        let mut out = String::new();
        if !title.is_empty() {
            out.push_str(&format!("标题: {}\n\n", title));
        }
        out.push_str(&text);
        if out.chars().count() > max_length {
            out = crate::util::truncate_plain(&out, max_length);
        }
        if out.is_empty() {
            "页面无正文内容".to_string()
        } else {
            out
        }
    }
}

/// 响应编码：头 charset > meta charset > UTF-8（简化 meta 探测：前 4KB Latin-1 粗解找 charset）
fn decode_html(raw: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(raw) {
        return s.to_string();
    }
    let head = String::from_utf8_lossy(&raw[..raw.len().min(4096)]).to_lowercase();
    let charset = head
        .split("charset=")
        .nth(1)
        .map(|s| s.trim_start().chars().take(20).collect::<String>())
        .map(|s| s.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).next().unwrap_or("").to_string())
        .unwrap_or_default();
    match encoding_rs::Encoding::for_label(charset.as_bytes()) {
        Some(enc) => enc.decode(raw).0.into_owned(),
        None => encoding_rs::GBK.decode(raw).0.into_owned(),
    }
}

fn extract_region(html: &str, tag: &str) -> Option<String> {
    let open = format!("<{}", tag);
    let start = html.to_lowercase().find(&open)?;
    let close_tag = format!("</{}", tag);
    let end = html.to_lowercase()[start..].find(&close_tag).map(|i| start + i + close_tag.len())?;
    Some(html[start..end].to_string())
}

fn extract_tag(html: &str, tag: &str) -> Option<String> {
    let region = extract_region(html, tag)?;
    Some(strip_tags(&region))
}

fn extract_meta(html: &str, name: &str) -> Option<String> {
    let re = Regex::new(&format!(r#"(?is)<meta[^>]+name=["']{}["'][^>]+content=["']([^"']*)["']"#, name)).ok()?;
    re.captures(html).map(|c| c[1].to_string())
}

/// HTML → 纯文本：剔 script/style/noscript/注释；块级标签转换行保段落；实体解码
fn html_to_text(html: &str) -> String {
    let re_remove = Regex::new(r"(?is)<script\b.*?</script>|<style\b.*?</style>|<noscript\b.*?</noscript>|<!--.*?-->").unwrap();
    let cleaned = re_remove.replace_all(html, "");
    let re_block = Regex::new(r"(?i)</?(p|div|br|li|tr|h[1-6]|section|article|blockquote|pre|table|ul|ol)\b[^>]*>").unwrap();
    let with_breaks = re_block.replace_all(&cleaned, "\n");
    strip_tags(&with_breaks)
}

fn strip_tags(s: &str) -> String {
    let re = Regex::new(r"(?s)<[^>]*>").unwrap();
    let text = re.replace_all(s, "");
    let decoded = decode_entities(&text);
    // 压缩空行
    let re_blank = Regex::new(r"\n\s*\n+").unwrap();
    re_blank.replace_all(decoded.trim(), "\n\n").to_string()
}

fn decode_entities(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

// ───────────────────────── http_request ─────────────────────────

pub struct HttpTool;

#[async_trait]
impl FunctionTool for HttpTool {
    fn name(&self) -> &str {
        "http_request"
    }
    fn description(&self) -> &str {
        "发送HTTP请求，支持GET/POST/PUT/DELETE等方法，用于调用外部API服务"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("url", "请求地址URL", "string", true),
            Parameter::new("headers", "请求头，JSON对象格式，如{\"Content-Type\":\"application/json\"}", "object", false),
            Parameter::new("method", "HTTP方法（GET/POST/PUT/DELETE/PATCH/HEAD/OPTIONS），默认GET", "string", false),
            Parameter::new("body", "请求体（POST/PUT等使用）", "string", false),
        ]
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        let Some(url) = arg_str(args, "url") else {
            return "错误：url 参数不能为空".into();
        };
        let method = arg_str(args, "method").unwrap_or_else(|| "GET".into()).to_uppercase();
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        let mut req = match method.as_str() {
            "POST" => client.post(&url),
            "PUT" => client.put(&url),
            "DELETE" => client.delete(&url),
            "PATCH" => client.patch(&url),
            "HEAD" => client.head(&url),
            "OPTIONS" => client.request(reqwest::Method::OPTIONS, &url),
            _ => client.get(&url),
        };
        if let Some(Value::Object(headers)) = args.get("headers") {
            for (k, v) in headers {
                if let Some(vs) = v.as_str() {
                    req = req.header(k, vs);
                }
            }
        }
        if let Some(body) = arg_str(args, "body") {
            req = req.body(body);
        }
        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                return json!({"error": format!("请求失败: {}", e)}).to_string();
            }
        };
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        json!({"status": status, "method": method, "url": url, "data": crate::util::truncate_plain(&text, 20_000)}).to_string()
    }
}

// ───────────────────────── 搜索四件套（scraping） + tavily ─────────────────────────

#[derive(Debug, Clone, serde::Serialize)]
pub struct SearchHit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

fn hits_to_output(query: &str, hits: &[SearchHit]) -> String {
    if hits.is_empty() {
        return format!("未搜索到与「{}」相关的结果", query);
    }
    let mut sb = format!("「{}」的搜索结果（{} 条）:\n\n", query, hits.len());
    for (i, h) in hits.iter().enumerate() {
        sb.push_str(&format!("{}. {}\n   链接: {}\n   摘要: {}\n\n", i + 1, h.title, h.url, h.snippet));
    }
    sb
}

async fn fetch_html(url: &str) -> Option<String> {
    let resp = http_client().get(url).header("User-Agent", UA).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let raw = resp.bytes().await.ok()?;
    Some(decode_html(&raw))
}

/// 从 HTML 抽取搜索结果：标题（h3/a）+ 链接 + 摘要（相邻文本块），通用版（各引擎差异靠 host 修正）
async fn scrape_generic(query: &str, url: &str, max_results: usize, url_prefix: Option<&str>) -> Vec<SearchHit> {
    let Some(html) = fetch_html(url).await else { return Vec::new() };
    let item_re = Regex::new(r#"(?is)<h3[^>]*>\s*<a[^>]+href=["']([^"']+)["'][^>]*>(.*?)</a>"#).unwrap();
    let mut hits = Vec::new();
    for cap in item_re.captures_iter(&html) {
        let mut link = strip_tags(&cap[1]).trim().to_string();
        if let Some(prefix) = url_prefix {
            if link.starts_with('/') {
                link = format!("{}{}", prefix, link);
            }
        }
        // 百度跳转链 /url?q= 解码
        if let Some(rest) = link.strip_prefix("/url?q=") {
            link = rest.split('&').next().unwrap_or(rest).to_string();
        }
        let title = decode_entities(&strip_tags(&cap[2])).trim().to_string();
        if title.is_empty() {
            continue;
        }
        hits.push(SearchHit { title, url: link, snippet: String::new() });
        if hits.len() >= max_results {
            break;
        }
    }
    // 摘要：抓取每个结果附近的描述块（简化：页面级文本中找 title 后的前 160 字符）
    let plain = html_to_text(&html);
    for h in hits.iter_mut() {
        if let Some(pos) = plain.find(&h.title) {
            let tail: String = plain[pos + h.title.len()..].chars().take(200).collect();
            let tail = tail.trim_start_matches(|c: char| c.is_whitespace() || c == '-' || c == '.');
            h.snippet = tail.chars().take(160).collect();
        }
    }
    let _ = query;
    hits
}

macro_rules! search_tool {
    ($name:ident, $tool_name:literal, $desc:literal, $url:expr, $prefix:expr) => {
        pub struct $name;

        #[async_trait]
        impl FunctionTool for $name {
            fn name(&self) -> &str {
                $tool_name
            }
            fn description(&self) -> &str {
                $desc
            }
            fn parameters(&self) -> Vec<Parameter> {
                vec![
                    Parameter::new("query", "搜索查询语句", "string", true),
                    Parameter::new("max_results", "返回结果数量，默认10", "number", false),
                ]
            }
            fn is_read_only(&self) -> bool {
                true
            }
            async fn execute(&self, args: &Map<String, Value>) -> String {
                let Some(query) = arg_str(args, "query") else {
                    return "错误：query 参数不能为空".into();
                };
                let max = arg_i64(args, "max_results").unwrap_or(10).clamp(1, 30) as usize;
                let url = $url.replace("{q}", &urlencode(&query));
                let hits = scrape_generic(&query, &url, max, $prefix).await;
                hits_to_output(&query, &hits)
            }
        }
    };
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

search_tool!(
    BaiduSearchTool,
    "baidu_search",
    "使用百度进行网络搜索（免费，无需 API Key，国内可用）。返回搜索结果的标题、链接和摘要。",
    "https://www.baidu.com/s?wd={q}&rn=10",
    None::<&str>
);
search_tool!(
    BingSearchTool,
    "bing_search",
    "使用必应进行网络搜索（免费，无需 API Key）。返回搜索结果的标题、链接和摘要。",
    "https://cn.bing.com/search?q={q}",
    None::<&str>
);
search_tool!(
    GoogleSearchTool,
    "google_search",
    "使用谷歌进行网络搜索（免费 scraping，需代理环境）。返回搜索结果的标题、链接和摘要。",
    "https://www.google.com/search?q={q}&num=10",
    None::<&str>
);
search_tool!(
    DuckDuckGoSearchTool,
    "duckduckgo_search",
    "使用 DuckDuckGo 进行网络搜索（免费，隐私优先，需代理环境）。返回搜索结果的标题、链接和摘要。",
    "https://html.duckduckgo.com/html/?q={q}",
    None::<&str>
);

pub struct TavilySearchTool {
    pub api_key: String,
}

#[async_trait]
impl FunctionTool for TavilySearchTool {
    fn name(&self) -> &str {
        "tavily_search"
    }
    fn description(&self) -> &str {
        "使用 Tavily 进行网络搜索（官方 API，需 API Key，AI 优化摘要）。返回结果的标题、链接、内容与相关性得分。"
    }
    fn parameters(&self) -> Vec<Parameter> {
        vec![
            Parameter::new("query", "搜索查询语句", "string", true),
            Parameter::new("max_results", "返回结果数量，默认10", "number", false),
        ]
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(&self, args: &Map<String, Value>) -> String {
        if self.api_key.is_empty() {
            return "错误：未配置 TAVILY_API_KEY，无法使用 tavily_search".into();
        }
        let Some(query) = arg_str(args, "query") else {
            return "错误：query 参数不能为空".into();
        };
        let max = arg_i64(args, "max_results").unwrap_or(10).clamp(1, 20);
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .unwrap_or_default();
        let resp = client
            .post("https://api.tavily.com/search")
            .bearer_auth(&self.api_key)
            .json(&json!({"query": query, "max_results": max}))
            .send()
            .await;
        match resp {
            Ok(r) => match r.json::<Value>().await {
                Ok(v) => {
                    let mut sb = format!("「{}」的搜索结果:\n\n", query);
                    if let Some(results) = v["results"].as_array() {
                        for (i, item) in results.iter().enumerate() {
                            sb.push_str(&format!(
                                "{}. {}\n   链接: {}\n   内容: {}\n   得分: {}\n\n",
                                i + 1,
                                item["title"].as_str().unwrap_or_default(),
                                item["url"].as_str().unwrap_or_default(),
                                crate::util::truncate_plain(item["content"].as_str().unwrap_or_default(), 300),
                                item["score"].as_f64().unwrap_or(0.0)
                            ));
                        }
                    }
                    sb
                }
                Err(e) => format!("错误：解析 Tavily 响应失败 - {}", e),
            },
            Err(e) => format!("错误：Tavily 请求失败 - {}", e),
        }
    }
}
