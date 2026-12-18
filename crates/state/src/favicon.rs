//! A site's icon, looked for on the site itself: the icons its home page declares, else
//! `/favicon.ico`.

use std::cmp::Reverse;
use std::io::Read;
use std::time::Duration;

use ureq::{Agent, ResponseExt};
use url::Url;

pub(crate) const TIMEOUT: Duration = Duration::from_secs(8);
/// The most read of a home page, looking for the end of its head, where icons are declared.
const HEAD_LIMIT: usize = 2 << 20;
const CHUNK: usize = 64 << 10;
/// The largest icon read.
const ICON_LIMIT: u64 = 1 << 20;

/// The site could not be reached: try again later.
pub struct Unreachable;

/// The site's icon as a PNG, or `None` when it has none.
pub fn fetch(host: &str, secure: bool) -> Result<Option<Vec<u8>>, Unreachable> {
    let agent: Agent = Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();
    let scheme = if secure { "https" } else { "http" };
    let home = Url::parse(&format!("{scheme}://{host}/")).map_err(|_| Unreachable)?;
    let (base, page) = match agent.get(home.as_str()).call() {
        Ok(mut response) => {
            let base = Url::parse(&response.get_uri().to_string()).unwrap_or_else(|_| home.clone());
            (base, head(response.body_mut().as_reader()))
        }
        Err(ureq::Error::StatusCode(_)) => (home, String::new()),
        Err(_) => return Err(Unreachable),
    };
    let candidates = icons(&page)
        .into_iter()
        .filter_map(|href| base.join(&href).ok())
        .chain(base.join("/favicon.ico").ok());
    for url in candidates {
        let bytes = agent
            .get(url.as_str())
            .call()
            .ok()
            .and_then(|mut response| {
                response
                    .body_mut()
                    .with_config()
                    .limit(ICON_LIMIT)
                    .read_to_vec()
                    .ok()
            });
        if let Some(png) = bytes.and_then(|bytes| storage::favicon(&bytes)) {
            return Ok(Some(png));
        }
    }
    Ok(None)
}

/// A page read up to the end of its head, or as far as it goes before an error or the limit.
pub(crate) fn head(mut body: impl Read) -> String {
    let mut page = Vec::new();
    let mut chunk = vec![0; CHUNK];
    while page.len() < HEAD_LIMIT {
        let Ok(read @ 1..) = body.read(&mut chunk) else {
            break;
        };
        // From a bit before the new bytes: the tag may straddle two chunks.
        let from = page.len().saturating_sub("</head>".len());
        page.extend_from_slice(&chunk[..read]);
        if page[from..]
            .windows("</head>".len())
            .any(|window| window.eq_ignore_ascii_case(b"</head>"))
        {
            break;
        }
    }
    String::from_utf8_lossy(&page).into_owned()
}

/// The icons a page's `<link>` tags declare, best first: those for a dark color scheme, as the
/// app is dark, then the largest `icon`, then the `apple-touch-icon`.
fn icons(page: &str) -> Vec<String> {
    let lower = page.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(start) = lower[from..].find("<link").map(|at| from + at) {
        let end = lower[start..]
            .find('>')
            .map_or(lower.len(), |at| start + at);
        from = end;
        let attribute = |name| attribute(&page[start..end], &lower[start..end], name);
        let Some(rel) = attribute("rel") else {
            continue;
        };
        let rel = rel.to_ascii_lowercase();
        let rank = if rel.split_whitespace().any(|rel| rel == "icon") {
            0
        } else if rel.split_whitespace().any(|rel| rel == "apple-touch-icon") {
            1
        } else {
            continue;
        };
        let Some(href) = attribute("href").filter(|href| !href.is_empty()) else {
            continue;
        };
        let size = attribute("sizes")
            .and_then(|sizes| sizes.split(['x', 'X']).next()?.parse::<u32>().ok())
            .unwrap_or(0);
        let media: String = attribute("media")
            .unwrap_or_default()
            .to_ascii_lowercase()
            .split_whitespace()
            .collect();
        let scheme = if media.contains("prefers-color-scheme:dark") {
            0
        } else if media.contains("prefers-color-scheme:light") {
            2
        } else {
            1
        };
        found.push((scheme, rank, Reverse(size), href.replace("&amp;", "&")));
    }
    found.sort();
    found.into_iter().map(|(.., href)| href).collect()
}

/// An attribute's value in a tag, found in its lowercase copy: both have the same offsets.
pub(crate) fn attribute<'a>(tag: &'a str, lower: &str, name: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some(at) = lower[from..].find(name).map(|found| from + found) {
        from = at + name.len();
        if !lower[..at].ends_with(char::is_whitespace) {
            continue;
        }
        let Some(rest) = lower[from..].trim_start().strip_prefix('=') else {
            continue;
        };
        let value = &tag[lower.len() - rest.trim_start().len()..];
        return Some(match value.chars().next() {
            Some(quote @ ('"' | '\'')) => value[1..].split(quote).next().unwrap_or_default(),
            _ => value
                .split(char::is_whitespace)
                .next()
                .unwrap_or_default()
                .trim_end_matches('/'),
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_the_largest_icon() {
        let page = r#"<head>
            <LINK REL="apple-touch-icon" href="/touch.png">
            <link rel="shortcut icon" href="/favicon.ico?v=2&amp;x=1">
            <link data-rel="icon" rel=icon sizes=32x32 href=/32.png/>
            <link rel="stylesheet" href="/site.css">
        </head>"#;
        assert_eq!(
            icons(page),
            ["/32.png", "/favicon.ico?v=2&x=1", "/touch.png"]
        );
    }

    #[test]
    fn prefers_the_icon_for_a_dark_scheme() {
        let page = r#"
            <link rel="icon" sizes="64x64" href="/light.png" media="(prefers-color-scheme: light)">
            <link rel="icon" sizes="32x32" href="/any.png">
            <link rel="icon" sizes="16x16" href="/dark.png" media="(prefers-color-scheme:DARK)">
        "#;
        assert_eq!(icons(page), ["/dark.png", "/any.png", "/light.png"]);
    }

    #[test]
    fn reads_up_to_the_end_of_the_head() {
        let page = format!(
            "<head>{}</HEAD><body>{}",
            "a".repeat(CHUNK),
            "b".repeat(CHUNK * 4)
        );
        let read = head(page.as_bytes());
        assert!(read.len() < CHUNK * 3);
        assert!(read.contains("</HEAD>"));
    }

    #[test]
    fn a_page_without_icons_declares_none() {
        assert!(icons("<html><body>hello</body></html>").is_empty());
        assert!(icons("<link rel=\"icon\">").is_empty());
    }
}
