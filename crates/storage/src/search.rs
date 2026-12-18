//! Searching the clips: a clip matches when it holds every word typed, in any order, whatever
//! their case and accents.

/// Lowercase and without accents: "Été" reads as "ete", "Œuvre" as "oeuvre".
pub(crate) fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let mut folded = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match unaccented(c) {
            Some(letters) => folded.push_str(letters),
            // An accent written apart from its letter.
            None if ('\u{300}'..='\u{36f}').contains(&c) => {}
            None => folded.push(c),
        }
    }
    folded
}

/// Whether each of the `words`, already folded, is in one of the `texts`.
pub(crate) fn matches(words: &str, texts: &[Option<&str>]) -> bool {
    if words.trim().is_empty() {
        return true;
    }
    let texts: Vec<String> = texts.iter().flatten().map(|text| fold(text)).collect();
    words
        .split_whitespace()
        .all(|word| texts.iter().any(|text| text.contains(word)))
}

/// A lowercase Latin letter's, without its accent.
fn unaccented(c: char) -> Option<&'static str> {
    Some(match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ď' | 'đ' => "d",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
        'ĵ' => "j",
        'ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
        'œ' => "oe",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s",
        'ß' => "ss",
        'ţ' | 'ť' | 'ŧ' | 'ț' => "t",
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(query: &str, text: &str) -> bool {
        matches(&fold(query), &[Some(text)])
    }

    #[test]
    fn ignores_case_and_accents() {
        assert!(found("ete", "Bel Été"));
        assert!(found("ÉTÉ", "bel ete"));
        assert!(found("oeuvre", "Une Œuvre"));
        assert!(found("garcon", "Garçon"));
        assert!(found("strasse", "Straße"));
        // The accent typed apart from the letter, as some file names have it.
        assert!(found("ete", "e\u{301}te\u{301}"));
        assert!(!found("été", "etc"));
    }

    #[test]
    fn needs_every_word_in_any_order() {
        assert!(found("world hello", "Hello brave World"));
        assert!(found("  hello   world ", "hello world"));
        assert!(!found("hello moon", "Hello World"));
        assert!(found("", "anything"));
    }

    #[test]
    fn a_word_can_match_any_of_the_texts() {
        assert!(matches(
            &fold("notepad hello"),
            &[Some("Hello"), Some("Notepad")]
        ));
        assert!(!matches(&fold("edge"), &[Some("Hello"), None]));
    }
}
