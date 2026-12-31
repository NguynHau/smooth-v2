//! Translating into Vietnamese with Microsoft Translator: what it is asked, and what its answers mean.
use serde_json::{json, Value};

/// Languages to choose from, with the names they have for themselves. Any other one is recognised.
pub const FROM: [(&str, &str); 5] = [("en", "English"), ("zh-Hans", "中文"), ("ja", "日本語"), ("ko", "한국어"), ("fr", "Français")];
/// So many characters at once, a few pages. The free amount is counted in characters.
pub const MOST: usize = 5000;
const INTO: &str = "vi";

#[derive(Clone, Debug, PartialEq)]
pub struct Translated {
    pub text: String,
    /// The code of the language it was recognised as, unless that was given.
    pub from: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The key is wrong, or it belongs to another region.
    Key,
    /// The free amount is used up, or it was too much at once.
    Limit,
    Silent,
}

/// `from`: the code of the language, or nothing to have it recognised.
pub fn address(from: &str) -> String {
    let from = FROM.iter().find(|l| l.0 == from).map_or(String::new(), |l| format!("&from={}", l.0));
    format!("https://api.cognitive.microsofttranslator.com/translate?api-version=3.0&to={INTO}{from}")
}
pub fn question(text: &str) -> String {
    json!([{ "Text": text }]).to_string()
}
/// What `status` and the document that came with it say.
pub fn answer(status: u32, body: &str) -> Result<Translated, Trouble> {
    match status {
        200 => {
            let v: Value = serde_json::from_str(body).map_err(|_| Trouble::Silent)?;
            let text = v[0]["translations"][0]["text"].as_str().ok_or(Trouble::Silent)?;
            Ok(Translated { text: text.into(), from: v[0]["detectedLanguage"]["language"].as_str().map(Into::into) })
        }
        401 => Err(Trouble::Key),
        403 | 429 => Err(Trouble::Limit),
        _ => Err(Trouble::Silent),
    }
}

/// A key as it was pasted, if it can be one. It goes into the head of a request, so nothing else may be in it.
pub fn key(typed: &str) -> Option<String> {
    let k = typed.trim();
    ((20..=200).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| k.into())
}
/// The region of a key. Azure writes `Southeast Asia` in some places and `southeastasia` in others.
pub fn region(typed: &str) -> String {
    let r: String = typed.chars().filter(char::is_ascii_alphanumeric).take(40).collect::<String>().to_ascii_lowercase();
    // The one of a key for everywhere is left out.
    if r == "global" {
        String::new()
    } else {
        r
    }
}
/// What a language calls itself, or its code.
pub fn name(code: &str) -> String {
    let ours = match code {
        "zh-Hans" => "zh-cn",
        "zh-Hant" => "zh-tw",
        c => c,
    };
    let known = FROM.iter().find(|l| l.0 == code).map(|l| l.1);
    known.or_else(|| crate::i18n::find(ours).map(|l| l.name())).unwrap_or(code).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_for_vietnamese() {
        assert!(address("").ends_with("&to=vi"));
        assert!(address("ja").ends_with("&to=vi&from=ja"));
        assert!(address("x&to=de").ends_with("&to=vi"), "only what is known");
        assert_eq!(question("a \"b\"\n"), r#"[{"Text":"a \"b\"\n"}]"#);
    }
    #[test]
    fn answers_and_troubles() {
        let found = answer(200, r#"[{"detectedLanguage":{"language":"en","score":1.0},"translations":[{"text":"Xin chào","to":"vi"}]}]"#);
        assert_eq!(found, Ok(Translated { text: "Xin chào".into(), from: Some("en".into()) }));
        assert_eq!(answer(200, r#"[{"translations":[{"text":"Chào","to":"vi"}]}]"#).unwrap().from, None);
        assert_eq!(answer(200, "[]"), Err(Trouble::Silent));
        assert_eq!(answer(200, "<html>"), Err(Trouble::Silent));
        assert_eq!([401, 403, 429, 500, 0].map(|s| answer(s, "{}").unwrap_err()), [Trouble::Key, Trouble::Limit, Trouble::Limit, Trouble::Silent, Trouble::Silent]);
    }
    #[test]
    fn keys_and_regions() {
        assert_eq!(key(" 0123456789abcdef0123456789ABCDEF\n").as_deref(), Some("0123456789abcdef0123456789ABCDEF"));
        for wrong in ["", "short", "0123456789abcdef 0123456789abcdef", "0123456789abcdef\r\nHost: example", "https://example.com/a/long/address"] {
            assert_eq!(key(wrong), None, "{wrong}");
        }
        assert_eq!([region("Southeast Asia"), region(" eastus2 "), region("Global"), region("a\r\nb: c")], ["southeastasia", "eastus2", "", "abc"]);
    }
    #[test]
    fn names_of_languages() {
        assert_eq!([name("en"), name("zh-Hans"), name("de"), name("tlh")], ["English", "中文", "Deutsch", "tlh"]);
    }
}
