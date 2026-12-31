use std::str::FromStr;

#[cfg(all(
    any(feature = "mediawiki-hant", feature = "opencc-hant"),
    any(feature = "mediawiki-tw", feature = "opencc-tw"),
    any(feature = "mediawiki-hk", feature = "opencc-hk"),
    any(feature = "mediawiki-hans", feature = "opencc-hans"),
    any(feature = "mediawiki-cn", feature = "opencc-cn")
))]
use itertools::Itertools;

use console_error_panic_hook;
use wasm_bindgen::prelude::*;

use crate::{
    get_builtin_converter, Variant, ZhConverterBuilder, ENABLED_TARGET_VARIANTS,
};

// #[wasm_bindgen(typescript_custom_section)]
// const COMMIT_HASH: &str = concat!("COMMIT_HASH", env!("VERGEN_GIT_SHA"));
// #[wasm_bindgen(typescript_custom_section)]
// const BUILD_TIMESTAMP: &str = env!("VERGEN_BUILD_TIMESTAMP");
// #[wasm_bindgen(typescript_custom_section)]
// const MEDIAWIKI_COMMIT_HASH: &str = env!("MEDIAWIKI_COMMIT_HASH");

// #[allow(dead_code)]
// #[wasm_bindgen]
// pub struct BuildInfo {
//     timestamp: &'static str,
//     commit_hash: &'static str,
//     mediawiki_commit_hash: &'static str,
// }

#[wasm_bindgen]
pub fn get_build_timestamp() -> Option<String> {
    option_env!("VERGEN_BUILD_TIMESTAMP").map(|s| s.into())
}

#[wasm_bindgen]
pub fn get_commit() -> Option<String> {
    option_env!("VERGEN_GIT_SHA").map(|s| s.into())
}

#[wasm_bindgen]
pub fn get_mediawiki_commit() -> Option<String> {
    option_env!("MEDIAWIKI_COMMIT_HASH").map(|s| s.into())
}

#[wasm_bindgen]
pub fn get_opencc_commit() -> Option<String> {
    option_env!("OPENCC_COMMIT_HASH").map(|s| s.into())
}

#[wasm_bindgen]
pub fn get_enabled_target_variants() -> Option<String> {
    use itertools::Itertools;
    Some(format!(
        "[{}]",
        ENABLED_TARGET_VARIANTS
            .iter()
            .format_with(",", |v, f| f(&format_args!("\"{v}\"")))
    ))
}

/// Convert text to a target Chinese variant.
///
/// Supported target variants: zh, zh-Hant, zh-Hans, zh-TW, zh-HK, zh-MO, zh-CN, zh-SG, zh-MY.
/// If `wikitext` is `True`, inline conversion rules such as `-{foo...bar}-` are parsed.
/// `rules` should be line-seperated in MediaWiki syntax without -{ or }- tags, like
/// `zh-hans:鹿; zh-hant:馬`.
/// Rules removing entries from built-in tables are not supported and are silently ignored.
/// 
/// With `cjk-compat` feature enabled by default, `normalize_cjk_compat` is applied in a prepass.
#[wasm_bindgen]
pub fn zhconv(text: &str, target: &str, wikitext: Option<bool>, rules: Option<String>) -> String {
    console_error_panic_hook::set_once();

    let wikitext = wikitext.unwrap_or(false);
    let target = Variant::from_str(target).expect("Unsupported target variant");
    let converter = get_builtin_converter(target);
    // Set target explicitly: omitting it defaults to `Variant::Zh`, for which
    // `conv_lines` yields no bidirectional pairs (breaking custom rules / CGroups).
    let mut builder = rules.map(|rs| {
        ZhConverterBuilder::new()
            .target(target)
            .conv_lines(rs.lines())
    });
    // Entry-point policy (mirrors the `zhconv()` helper): normalize CJK
    // compatibility ideographs first; converters themselves never do by default.
    if wikitext {
        #[cfg(feature = "cjk-compat")]
        let preprocess: Option<for<'a> fn(&'a str) -> std::borrow::Cow<'a, str>> = Some(crate::normalize_cjk_compat);
        #[cfg(not(feature = "cjk-compat"))]
        let preprocess: Option<for<'a> fn(&'a str) -> std::borrow::Cow<'a, str>> = None;
        converter.convert_as_wikitext(text, &mut builder, true, true, preprocess)
    } else {
        #[cfg(feature = "cjk-compat")]
        let text: &str = &crate::normalize_cjk_compat(text);
        match builder {
            Some(builder) => converter.convert_with_secondary_converter(text, &builder.build()),
            None => converter.convert(text),
        }
    }
}

#[cfg(all(
    any(feature = "mediawiki-hant", feature = "opencc-hant",),
    any(feature = "mediawiki-hans", feature = "opencc-hans")
))]
#[wasm_bindgen]
pub fn is_hans(text: &str) -> bool {
    console_error_panic_hook::set_once();

    crate::is_hans(text)
}

#[cfg(all(
    any(feature = "mediawiki-hant", feature = "opencc-hant",),
    any(feature = "mediawiki-hans", feature = "opencc-hans")
))]
#[wasm_bindgen]
pub fn is_hans_confidence(text: &str) -> f32 {
    console_error_panic_hook::set_once();

    crate::is_hans_confidence(text)
}

#[cfg(all(
    any(feature = "mediawiki-hant", feature = "opencc-hant"),
    any(feature = "mediawiki-tw", feature = "opencc-tw"),
    any(feature = "mediawiki-hk", feature = "opencc-hk"),
    any(feature = "mediawiki-hans", feature = "opencc-hans"),
    any(feature = "mediawiki-cn", feature = "opencc-cn")
))]
#[wasm_bindgen]
pub fn infer_variant(text: &str) -> String {
    console_error_panic_hook::set_once();

    crate::infer_variant(text).to_string()
}

#[cfg(all(
    any(feature = "mediawiki-hant", feature = "opencc-hant"),
    any(feature = "mediawiki-tw", feature = "opencc-tw"),
    any(feature = "mediawiki-hk", feature = "opencc-hk"),
    any(feature = "mediawiki-hans", feature = "opencc-hans"),
    any(feature = "mediawiki-cn", feature = "opencc-cn")
))]
#[wasm_bindgen]
pub fn infer_variant_confidence(text: &str) -> String {
    console_error_panic_hook::set_once();

    crate::infer_variant_confidence(text)
        .into_iter()
        .map(|(v, c)| format!("{};q={:.3}", v, c))
        .join(", ")
}

#[cfg(feature = "cjk-compat")]                                                                                                
#[wasm_bindgen]                                                                                                               
pub fn normalize_cjk_compat(text: &str) -> String {                                                                           
    crate::normalize_cjk_compat(text).into_owned()                                                                            
}
