pub mod middleware;

use std::{collections::HashMap, sync::LazyLock};

use fluent_bundle::{FluentResource, concurrent::FluentBundle as ConcurrentFluentBundle};
use unic_langid::LanguageIdentifier;

pub const DEFAULT_LOCALE: &str = "en-US";

type Bundle = ConcurrentFluentBundle<FluentResource>;

static BUNDLES: LazyLock<HashMap<String, Bundle>> = LazyLock::new(|| {
    let mut map = HashMap::new();
    register(
        &mut map,
        "en-US",
        &[
            include_str!("locales/en-US/shared.ftl"),
            include_str!("locales/en-US/user.ftl"),
            include_str!("locales/en-US/order.ftl"),
            include_str!("locales/en-US/file.ftl"),
        ],
    );
    register(
        &mut map,
        "zh-CN",
        &[
            include_str!("locales/zh-CN/shared.ftl"),
            include_str!("locales/zh-CN/user.ftl"),
            include_str!("locales/zh-CN/order.ftl"),
            include_str!("locales/zh-CN/file.ftl"),
        ],
    );
    map
});

fn register(map: &mut HashMap<String, Bundle>, locale: &str, ftls: &[&str]) {
    let langid: LanguageIdentifier = locale.parse().expect("invalid locale identifier");
    let mut bundle = ConcurrentFluentBundle::new_concurrent(vec![langid]);
    for ftl in ftls {
        let resource = FluentResource::try_new(ftl.to_string()).expect("failed to parse FTL");
        bundle
            .add_resource(resource)
            .expect("failed to add FTL resource");
    }
    map.insert(locale.to_string(), bundle);
}

pub fn translate(locale: &str, key: &str) -> String {
    if let Some(text) = try_translate(locale, key) {
        return text;
    }
    if locale != DEFAULT_LOCALE
        && let Some(text) = try_translate(DEFAULT_LOCALE, key)
    {
        return text;
    }
    key.to_string()
}

fn try_translate(locale: &str, key: &str) -> Option<String> {
    let bundle = BUNDLES.get(locale)?;
    let msg = bundle.get_message(key)?;
    let pattern = msg.value()?;
    let mut errors = vec![];
    let value = bundle.format_pattern(pattern, None, &mut errors);
    Some(value.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_translate_known_key_zh() {
        assert_eq!(translate("zh-CN", "ok"), "操作成功");
    }

    #[test]
    fn test_translate_known_key_en() {
        assert_eq!(translate("en-US", "ok"), "OK");
    }

    #[test]
    fn test_translate_fallback_to_default() {
        let result = translate("ja", "ok");
        assert_eq!(result, "OK");
    }

    #[test]
    fn test_translate_unknown_key() {
        let result = translate("en-US", "no_such_key");
        assert_eq!(result, "no_such_key");
    }
}
