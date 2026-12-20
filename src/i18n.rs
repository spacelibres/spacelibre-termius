//! Native dialogs and application errors share the web UI's offline catalogs.
//! OpenSSH prompts, terminal bytes, host labels and remote paths are not translated.
use std::{
    collections::HashMap,
    sync::{LazyLock, RwLock},
};
type Dictionary = HashMap<String, String>;
static DATA: LazyLock<HashMap<String, Dictionary>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/native.json")))
        .expect("validated locale data")
});
static ACTIVE: RwLock<&'static str> = RwLock::new("en");

pub fn current() -> &'static str {
    *ACTIVE.read().unwrap()
}
pub fn set(language: &str) {
    if let Some((key, _)) = DATA.get_key_value(language) {
        *ACTIVE.write().unwrap() = key.as_str()
    }
}
pub fn tr(message: &'static str) -> &'static str {
    let tag = *ACTIVE.read().unwrap();
    DATA.get(tag)
        .and_then(|d| d.get(message))
        .map(String::as_str)
        .unwrap_or(message)
}
#[test]
fn all_native_languages_are_embedded() {
    assert_eq!(DATA.len(), 23);
    for (code, dict) in DATA.iter() {
        assert!(dict.len() > 60, "{code}");
        assert!(!dict["Close all terminals and forwarding connections?"].is_empty())
    }
}
