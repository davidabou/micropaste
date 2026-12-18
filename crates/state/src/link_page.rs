//! What a link's page shows when it is shared, as its head declares it: its title, from
//! `og:title`, else `twitter:title`, else `<title>`, and its image, from `og:image`, else
//! `twitter:image`.

use ureq::{Agent, ResponseExt};
use url::Url;

use storage::{Kind, LinkImage};

use crate::favicon::{TIMEOUT, Unreachable, attribute, head};

/// The largest image read.
const IMAGE_LIMIT: u64 = 8 << 20;
/// The tags naming the image, best first.
const IMAGES: [&str; 5] = [
    "og:image",
    "og:image:secure_url",
    "og:image:url",
    "twitter:image",
    "twitter:image:src",
];
/// The tags naming the title, best first, before the page's own.
const TITLES: [&str; 2] = ["og:title", "twitter:title"];

/// What a link's page shows when it is shared.
#[derive(Clone, Default, Debug)]
pub struct LinkPage {
    pub title: Option<String>,
    pub image: Option<LinkImage>,
}

/// The link's page title and image, or neither when it has none.
pub fn fetch(link: &str) -> Result<LinkPage, Unreachable> {
    let Ok(page_url) = Url::parse(&Kind::address(link)) else {
        return Ok(LinkPage::default());
    };
    let agent: Agent = Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();
    let (base, page) = match agent.get(page_url.as_str()).call() {
        Ok(mut response) => {
            let base = Url::parse(&response.get_uri().to_string()).unwrap_or(page_url);
            (base, head(response.body_mut().as_reader()))
        }
        Err(ureq::Error::StatusCode(_)) => return Ok(LinkPage::default()),
        Err(_) => return Err(Unreachable),
    };
    let metas = metas(&page);
    let image = ranked(&metas, &IMAGES)
        .into_iter()
        .filter_map(|href| base.join(&href).ok())
        .find_map(|url| {
            let bytes = agent
                .get(url.as_str())
                .call()
                .ok()
                .and_then(|mut response| {
                    response
                        .body_mut()
                        .with_config()
                        .limit(IMAGE_LIMIT)
                        .read_to_vec()
                        .ok()
                })?;
            LinkImage::read(&bytes)
        });
    Ok(LinkPage {
        title: title(&page, &metas),
        image,
    })
}

/// The page's title: the one it shares, else its own.
fn title(page: &str, metas: &[(&str, String)]) -> Option<String> {
    ranked(metas, &TITLES)
        .into_iter()
        .chain(own_title(page))
        .map(|title| title.split_whitespace().collect::<Vec<_>>().join(" "))
        .find(|title| !title.is_empty())
}

/// The text of the page's `<title>` tag.
fn own_title(page: &str) -> Option<String> {
    let lower = page.to_ascii_lowercase();
    let tag = lower.find("<title")?;
    let start = tag + lower[tag..].find('>')? + 1;
    let end = start + lower[start..].find("</title")?;
    Some(decode(&page[start..end]))
}

/// The `<meta>` tags' names and contents, as declared.
fn metas(page: &str) -> Vec<(&str, String)> {
    let lower = page.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(start) = lower[from..].find("<meta").map(|at| from + at) {
        let end = lower[start..]
            .find('>')
            .map_or(lower.len(), |at| start + at);
        from = end;
        let attribute = |name| attribute(&page[start..end], &lower[start..end], name);
        let name = ["property", "name"].into_iter().find_map(attribute);
        if let (Some(name), Some(content)) = (name, attribute("content")) {
            found.push((name, decode(content)));
        }
    }
    found
}

/// The contents of the tags named `names`, best first, without the empty ones.
fn ranked(metas: &[(&str, String)], names: &[&str]) -> Vec<String> {
    let mut found: Vec<_> = metas
        .iter()
        .filter(|(_, content)| !content.trim().is_empty())
        .filter_map(|(name, content)| {
            let rank = names
                .iter()
                .position(|wanted| name.eq_ignore_ascii_case(wanted))?;
            Some((rank, content.clone()))
        })
        .collect();
    // Stable: of the same rank, the first declared first.
    found.sort_by_key(|(rank, _)| *rank);
    found.dedup_by(|a, b| a.1 == b.1);
    found.into_iter().map(|(_, content)| content).collect()
}

/// HTML text with its character references written out: `&amp;`, `&#39;`, `&#x2014;`…
fn decode(text: &str) -> String {
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        decoded.push_str(&rest[..at]);
        rest = &rest[at..];
        let reference = rest[1..]
            .find(';')
            .filter(|&end| end <= 10)
            .and_then(|end| Some((character(&rest[1..=end])?, end + 2)));
        match reference {
            Some((character, length)) => {
                decoded.push(character);
                rest = &rest[length..];
            }
            None => {
                decoded.push('&');
                rest = &rest[1..];
            }
        }
    }
    decoded.push_str(rest);
    decoded
}

/// The character a reference names, between its `&` and its `;`.
fn character(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        return char::from_u32(code);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_the_open_graph_image() {
        let page = r#"<head>
            <meta name="twitter:image" content="/card.png">
            <META PROPERTY="og:image" CONTENT="https://cdn.site/og.jpg?a=1&amp;b=2" />
            <meta property="og:title" content="Title">
            <meta property="og:image:secure_url" content="https://cdn.site/secure.jpg">
        </head>"#;
        assert_eq!(
            ranked(&metas(page), &IMAGES),
            [
                "https://cdn.site/og.jpg?a=1&b=2",
                "https://cdn.site/secure.jpg",
                "/card.png"
            ]
        );
    }

    #[test]
    fn a_page_without_an_image_declares_none() {
        let empty = "<meta property=\"og:image\" content=\"\">";
        assert!(ranked(&metas(empty), &IMAGES).is_empty());
        let plain = "<html><body>hello</body></html>";
        assert!(ranked(&metas(plain), &IMAGES).is_empty());
    }

    #[test]
    fn the_shared_title_comes_before_the_page_s_own() {
        let page = r#"<head><title>Own</title>
            <meta name="twitter:title" content="Card">
            <meta property="og:title" content="  Tom &amp; Jerry&#39;s
                page ">
        </head>"#;
        assert_eq!(
            title(page, &metas(page)).as_deref(),
            Some("Tom & Jerry's page")
        );
        let page = "<head><TITLE lang=\"en\">\n Own &#x2014; site </TITLE></head>";
        assert_eq!(title(page, &metas(page)).as_deref(), Some("Own — site"));
        assert_eq!(title("<head></head>", &[]), None);
    }

    #[test]
    fn unknown_references_are_left_as_written() {
        assert_eq!(decode("a &b c; &copy; &"), "a &b c; &copy; &");
    }
}
