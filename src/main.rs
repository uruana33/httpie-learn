use anyhow::{anyhow, Result};
use clap::Parser;
use colored::Colorize;
use mime::Mime;
use reqwest::{header, Client, Response, Url};
use std::str::FromStr;

use syntect::easy::HighlightLines;
use syntect::highlighting::{Style, ThemeSet};
use syntect::parsing::SyntaxSet;
use syntect::util::as_24_bit_terminal_escaped;

// 定义 HTTPie 的 CLI 的主⼊⼝，它包含若⼲个⼦命令
// 下⾯ /// 的注释是⽂档，clap 会将其作为 CLI 的帮助

/// A naive httpie implementation with Rust
#[derive(Parser, Debug)]
#[clap(version = "1.0", author = "uruana33 <uruana33@163.com>")]
struct Opts {
    #[clap(subcommand)]
    subcmd: SubCommand,
}

// ⼦命令分别对应不同的 HTTP ⽅法，⽬前只⽀持 get / post
#[derive(Parser, Debug)]
enum SubCommand {
    Get(Get),
    Post(Post),
}

/// feed get with an url and we will retrieve the response for you
#[derive(Parser, Debug)]
struct Get {
    // ⾃定义的参数解析函数
    #[clap(value_parser = parse_url)]
    url: String,
}

fn parse_url(s: &str) -> Result<String> {
    let _url: Url = s.parse()?;
    Ok(s.into())
}

#[derive(Debug, Clone, PartialEq)]
struct KvPair {
    key: String,
    value: String,
}

/// implement FromStr for KvPair
/// 碰到类型转换时,需要实现该Trait
impl FromStr for KvPair {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        // let mut split = s.splitn(2, '=');
        let mut split = s.split('=');
        // 闭包
        let err = || anyhow!(format!("Failed to parse key=value: {}", s));

        Ok(Self {
            // next(): 从迭代器中取第⼀个结果作为 key，迭代器返回 Some(T)/None
            // ok_or_else(): 我们将其转换成 Ok(T)/Err(E)，然后⽤ ? 处理错误
            key: (split.next().ok_or_else(err)?).to_string(),
            value: (split.next().ok_or_else(err)?).to_string(),
        })
    }
}

fn kv_body_parser(s: &str) -> Result<KvPair> {
    s.parse()
}

/// feed post with an url and optional key=value pairs. We will post the data
/// as JSON, and retrieve the response for you
#[derive(Parser, Debug)]
struct Post {
    #[clap(value_parser = parse_url)]
    url: String,
    #[clap(value_parser = kv_body_parser)]
    body: Vec<KvPair>,
}

#[tokio::main]
async fn main() -> Result<()> {
    println!("Hello, world!");
    let opts: Opts = Opts::parse();
    println!("{:?}", opts);
    let mut headers = header::HeaderMap::new();
    headers.insert(header::USER_AGENT, "Rust HTTPie".parse().unwrap());
    headers.insert("X-POWERED-BY", "Rust".parse()?);

    // Load these once at the start of your program
    let ps = SyntaxSet::load_defaults_newlines();
    let ts = ThemeSet::load_defaults();

    // 生成一个http客户端
    let client = reqwest::Client::builder()
        .default_headers(headers)
        .build()?;
    match opts.subcmd {
        SubCommand::Get(ref args) => get(client, args, &ps, &ts).await?,
        SubCommand::Post(ref args) => post(client, args, &ps, &ts).await?,
    };
    Ok(())
}

async fn get(client: Client, args: &Get, ps: &SyntaxSet, ts: &ThemeSet) -> Result<()> {
    let resp = client.get(&args.url).send().await?;
    // println!("Status: {}", resp.status());
    // println!("{:?}", resp.text().await?);
    print_response(resp, ps, ts).await?;
    Ok(())
}

use std::collections::HashMap;
async fn post(client: Client, args: &Post, ps: &SyntaxSet, ts: &ThemeSet) -> Result<()> {
    let mut body = HashMap::new();
    for pair in args.body.iter() {
        body.insert(&pair.key, &pair.value);
    }
    let resp = client.post(&args.url).json(&body).send().await?;
    // println!("Status: {}", resp.status());
    // println!("{:?}", resp.text().await?);
    print_response(resp, ps, ts).await?;
    Ok(())
}

fn print_status(resp: &Response) {
    let status = format!("{:?} {}", resp.version(), resp.status()).blue();
    println!("✅ {}", status);
}

fn print_headers(resp: &Response) {
    for (name, value) in resp.headers() {
        println!("🔗 {}: {:?}", name.to_string().green(), value);
    }
}

fn print_body(m: Option<Mime>, body: &String, ps: &SyntaxSet, ts: &ThemeSet) {
    match m {
        Some(v) if v.type_() == mime::APPLICATION && v.subtype() == mime::JSON => {
            // println!("{}", jsonxf::pretty_print(body).unwrap().cyan());
            let syntax = ps.find_syntax_by_extension("json").unwrap();
            let mut h = HighlightLines::new(syntax, &ts.themes["Solarized (dark)"]);
            let json_content = jsonxf::pretty_print(body).unwrap();
            let ranges: Vec<(Style, &str)> = h.highlight_line(&json_content, ps).unwrap();
            let escaped = as_24_bit_terminal_escaped(&ranges[..], true);
            print!("{}", escaped);
        }
        Some(v) => {
            println!("🌊🌊🌊 mime: {:?}", v);
            println!("🌊🌊🌊 {}", body)
        }
        None => {
            println!("❌❌❌ mime: None");
            println!("🌊🌊🌊 {}", body);
        }
    }
}

fn get_content_type(resp: &Response) -> Option<Mime> {
    resp.headers().get(header::CONTENT_TYPE).map(|v| {
        println!("🚗🔥 {:?}", v);
        v.to_str().unwrap().parse().unwrap()
    })
}

async fn print_response(resp: Response, ps: &SyntaxSet, ts: &ThemeSet) -> Result<()> {
    print_status(&resp);
    print_headers(&resp);
    let mime = get_content_type(&resp);
    let body = resp.text().await?;
    print_body(mime, &body, ps, ts);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_url_works() {
        assert!(parse_url("http://www.google.com").is_ok());
        assert!(parse_url("https://www.google.com").is_ok());
        assert!(parse_url("https://httpbin.org/post").is_ok());
        assert!(parse_url("https://httpbin.org/post?a=1&b=2").is_ok());
        assert!(parse_url("www.google.com").is_err());
        assert!(parse_url("abc").is_err());
    }

    #[test]
    fn parse_kv_pair_works() {
        assert!(kv_body_parser("a=1").is_ok());
        assert!(kv_body_parser("b=").is_ok());
        assert!(kv_body_parser("b").is_err());
        assert_eq!(
            kv_body_parser("a=1").unwrap(),
            KvPair {
                key: "a".into(),
                value: "1".into()
            }
        );
        assert_eq!(
            kv_body_parser("b=").unwrap(),
            KvPair {
                key: "b".into(),
                value: "".into()
            }
        );
    }
}
