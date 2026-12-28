//! Small helpers the tabs share.

use crate::{TITLE, fix, i18n};
use openidea_plugin::{NotificationLevel, PickItem, host};
use serde_json::Value;

pub fn array(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

pub fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

pub fn ask(key: &str, value: Option<&str>) -> Option<String> {
    host::input(i18n::t(key), value)
        .ok()
        .flatten()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

pub fn confirm(key: &str, about: &str) -> bool {
    host::confirm(i18n::t(key), about).unwrap_or(false)
}

/// One of `choices`, or `None` when dismissed.
pub fn pick(key: &str, choices: &[&str]) -> Option<String> {
    let items: Vec<PickItem> = choices.iter().map(|c| PickItem::new(c, c)).collect();
    host::pick(i18n::t(key), &items).ok().flatten()
}

pub fn open(url: &str) {
    if let Err(error) = host::open_url(url) {
        host::notify(NotificationLevel::Error, TITLE, &error.to_string());
    }
}

/// `browser` and `copy-link`, which every tab offers; false for any other action.
pub fn link(action: &str, url: &str) -> bool {
    match action {
        "browser" => open(url),
        "copy-link" => fix::copy_text(url),
        _ => return false,
    }
    true
}

/// Percent-encodes one part of a URL.
pub fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok());
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(byte) if bytes[i] == b'%' => {
                out.push(byte);
                i += 3;
            }
            _ => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The readable text of the HTML Azure stores in descriptions and comments.
pub fn plain(html: &str) -> String {
    let mut out = String::new();
    let mut tag = None::<String>;
    for c in html.chars() {
        match (&mut tag, c) {
            (None, '<') => tag = Some(String::new()),
            (Some(name), '>') => {
                let name = name
                    .trim_start_matches('/')
                    .split([' ', '/'])
                    .next()
                    .unwrap_or_default();
                if matches!(name, "br" | "p" | "div" | "li" | "tr")
                    && !out.is_empty()
                    && !out.ends_with('\n')
                {
                    out.push('\n');
                }
                tag = None;
            }
            (Some(name), c) => name.push(c),
            (None, c) => out.push(c),
        }
    }
    let out = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">");
    out.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
        .trim()
        .to_owned()
}
