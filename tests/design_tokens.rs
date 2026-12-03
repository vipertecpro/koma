//! The brand lives in `design/tokens.json`, shared by the website and the NativePHP app. The
//! website's `tokens.css` has to say exactly the same thing, or the two products drift apart.

use std::collections::BTreeMap;

use serde_json::Value;

type Tokens = BTreeMap<String, String>;

const CSS: &str = include_str!("../packages/ui/src/tokens.css");
const JSON: &str = include_str!("../design/tokens.json");

fn brand() -> Value {
    serde_json::from_str(JSON).expect("design/tokens.json is valid JSON")
}

fn group(brand: &Value, name: &str) -> Tokens {
    brand[name]
        .as_object()
        .unwrap_or_else(|| panic!("design/tokens.json has a \"{name}\" object"))
        .iter()
        .map(|(key, value)| {
            (
                key.clone(),
                value.as_str().expect("token values are strings").to_owned(),
            )
        })
        .collect()
}

/// The `--k-*` declarations of the block opened by `selector`, with whitespace collapsed.
fn css_block(selector: &str) -> Tokens {
    let start = CSS
        .find(selector)
        .unwrap_or_else(|| panic!("tokens.css has `{selector}`"))
        + selector.len();
    let body = &CSS[start..start + CSS[start..].find('}').expect("the block closes")];

    let mut without_comments = String::new();
    let mut rest = body;
    while let Some(open) = rest.find("/*") {
        without_comments.push_str(&rest[..open]);
        rest = &rest[open + rest[open..].find("*/").expect("the comment closes") + 2..];
    }
    without_comments.push_str(rest);

    without_comments
        .split(';')
        .filter_map(|declaration| declaration.trim().strip_prefix("--k-")?.split_once(':'))
        .map(|(name, value)| {
            (
                name.trim().to_owned(),
                value.split_whitespace().collect::<Vec<_>>().join(" "),
            )
        })
        .collect()
}

#[test]
fn the_dark_default_matches_the_brand() {
    let brand = brand();
    let dark = group(&brand, "dark");
    let base = group(&brand, "base");
    assert!(
        dark.keys().all(|key| !base.contains_key(key)),
        "a token is in both dark and base"
    );

    let mut expected = dark;
    expected.extend(base);
    assert_eq!(css_block(":root {"), expected);
}

#[test]
fn both_light_blocks_match_the_brand() {
    let light = group(&brand(), "light");
    assert_eq!(
        css_block(":root:not([data-theme='dark']) {"),
        light,
        "the system light theme"
    );
    assert_eq!(
        css_block(":root[data-theme='light'] {"),
        light,
        "the light theme chosen in Settings"
    );
}

#[test]
fn light_only_changes_tokens_that_exist() {
    let brand = brand();
    let dark = group(&brand, "dark");
    for key in group(&brand, "light").keys() {
        assert!(
            dark.contains_key(key),
            "light changes `{key}`, which dark doesn't define"
        );
    }
}

#[test]
fn the_app_hints_name_real_tokens() {
    let brand = brand();
    let mut all = group(&brand, "dark");
    all.extend(group(&brand, "base"));

    for (token, family) in group(&brand, "nativeFonts") {
        let stack = all.get(&token).unwrap_or_else(|| panic!("nativeFonts names `{token}`"));
        assert!(stack.contains(&family), "`{family}` isn't in the `{token}` stack");
    }
    for token in brand["webOnly"].as_array().expect("webOnly is a list") {
        let token = token.as_str().expect("webOnly lists names");
        assert!(all.contains_key(token), "webOnly names `{token}`, which doesn't exist");
    }
}
