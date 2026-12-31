//! zhconv-rs converts Chinese between Traditional, Simplified and regional variants, using
//! rulesets sourced from [MediaWiki/Wikipedia](https://github.com/wikimedia/mediawiki/blob/master/includes/Languages/Data/ZhConversion.php)
//! and [OpenCC](https://github.com/BYVoid/OpenCC/tree/master/data),
//! which are merged, flattened and then precompiled into [Aho-Corasick](https://en.wikipedia.org/wiki/Aho–Corasick_algorithm)
//! automata by [daachorse](https://github.com/daac-tools/daachorse) for single-pass, linear-time
//! conversions.
//!
//! As with MediaWiki and OpenCC, the accuracy is generally acceptable, but remains limited.
//! The converter optionally supports MediaWiki conversion syntax (ref: [1](https://zh.wikipedia.org/wiki/Module:CGroup),
//!  [2](https://zh.wikipedia.org/wiki/Help:高级字词转换语法)).
//!
//! ## Usage
//! ```toml
//! [dependencies]
//! # Bundle converters prebuilt from conversion tables sourced from MediaWiki (GPLv2.0+).
//! zhconv = { version = ... } # by default, features = ["compress", "mediawiki"].
//! # Bundle converters prebuilt from conversion tables sourced from OpenCC instead (Apache2.0).
//! zhconv = { version = ..., default-features = false, features = ["compress", "opencc"]}
//! # Combine conversion tables for one or more specific target variant(s) arbitrarily.
//! zhconv = { version = ..., default-features = false, features = ["compress", "opencc-hant", "mediawiki-hant", "opencc-hans", "mediawiki-tw"]}
//! ```
//!
//! ### Example
//! Convert simply:
//! ```
//! # #[cfg(any(feature = "mediawiki", feature = "opencc"))]
//! # {
//! use zhconv::{zhconv, Variant};
//! assert_eq!(zhconv("天干物燥 小心火烛", "zh-Hant".parse().unwrap()), "天乾物燥 小心火燭");
//! assert_eq!(zhconv("鼠曲草", Variant::ZhHant), "鼠麴草");
//! assert_eq!(zhconv("阿拉伯联合酋长国", Variant::ZhHant), "阿拉伯聯合酋長國");
//! // Region-specific phrasing differs by ruleset: MediaWiki adapts 酋长国 for TW,
//! // OpenCC without twp keeps script-only conversion; twp regionalizes it
//! // via TWPhrases (upstream data, not converter logic).
//! #[cfg(feature = "mediawiki")]
//! assert_eq!(zhconv("阿拉伯联合酋长国", Variant::ZhTW), "阿拉伯聯合大公國");
//! #[cfg(all(feature = "opencc", not(feature = "mediawiki"), not(feature = "opencc-twp")))]
//! assert_eq!(zhconv("阿拉伯联合酋长国", Variant::ZhTW), "阿拉伯聯合酋長國");
//! #[cfg(all(feature = "opencc", feature = "opencc-twp", not(feature = "mediawiki")))]
//! assert_eq!(zhconv("阿拉伯联合酋长国", Variant::ZhTW), "阿拉伯聯合大公國");
//! # for &target in zhconv::ENABLED_TARGET_VARIANTS {
//! #     for text in [
//! #         "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ",
//! #         "Formatter#start",
//! #         "Open Chinese Convert (OpenCC) Dictionary",
//! #         "File: Format: key value(s) License: Apache-2.0 Source: Used in configs:",
//! #         "https://github.com/ByVoid/OpenCC",
//! #         "~!@#$%^&*()_+`-={}|[]\\:\";'<>?,./ 1234567890",
//! #     ] {
//! #         assert_eq!(zhconv(text, target), text);
//! #     }
//! # }
//! # }
//! ```
//!
//! Using MediaWiki conversion syntax:
//! ```
//! # #[cfg(any(feature = "mediawiki", feature = "opencc"))]
//! # {
//! use zhconv::{zhconv_mw, Variant};
//! assert_eq!(zhconv_mw("天-{干}-物燥 小心火烛", "zh-Hant".parse::<Variant>().unwrap()), "天干物燥 小心火燭");
//! assert_eq!(zhconv_mw("-{zh-tw:鼠麴草;zh-cn:香茅}-是菊科草本植物。", Variant::ZhCN), "香茅是菊科草本植物。");
//! assert_eq!(zhconv_mw("菊科草本植物包括-{zh-tw:鼠麴草;zh-cn:香茅;}-等。", Variant::ZhTW), "菊科草本植物包括鼠麴草等。");
//! # }
//! ```
//! And more (note that such global rules always apply globally regardless of their
//! location, unlike in MediaWiki where they affect only the text that follows):
//! ```
//! # #[cfg(any(feature = "mediawiki", feature = "opencc"))]
//! # {
//! use zhconv::{zhconv_mw, Variant};
//! assert_eq!(zhconv_mw("-{H|zh:馬;zh-cn:鹿;}-馬克思主義", Variant::ZhCN), "鹿克思主义"); // add
//! assert_eq!(zhconv_mw("&二極體\n-{-|zh-hans:二极管; zh-hant:二極體}-\n", Variant::ZhCN), "&二极体\n\n"); // remove
//! # }
//! ```
//!
//! To customize the converter & conversion with fine-grained control, see [`ZhConverterBuilder`].
//! (De)Serialization of compiled converters is not supported yet.
//!
//! Other useful function:
//! ```
//! # #[cfg(any(feature = "mediawiki", feature = "opencc"))]
//! # {
//! use zhconv::{is_hans, is_hans_confidence, infer_variant, infer_variant_confidence};
//! assert!(is_hans("清乾隆嘉庆间刻本"));
//! assert!(!is_hans("秋冬濁而春夏清，晞於朝而生於夕"));
//! assert!(is_hans_confidence("滴瀝明花苑，葳蕤泫竹叢") < 0.5);
//! println!("{}", infer_variant("錦字緘愁過薊水，寒衣將淚到遼城"));
//! println!("{:?}", infer_variant_confidence("zhconv-rs 中文简繁及地區詞轉換"));
//! # }
//! ```

mod converter;
mod utils;

pub mod converters;

pub mod tables;

pub mod pagerules;
pub mod rule;
pub mod variant;

use self::utils::for_wasm;

for_wasm! {
    mod wasm;
}

#[cfg(feature = "cjk-compat")]
pub use self::converter::normalize_cjk_compat;
pub use self::converter::{ZhConverter, ZhConverterBuilder};
pub use self::converters::get_builtin_converter;
#[allow(unused_imports)]
use self::converters::*;
#[cfg(any(feature = "mediawiki-hans", feature = "opencc-hans"))]
pub use self::tables::ZH_HANS_TABLE;
#[cfg(any(feature = "mediawiki-hant", feature = "opencc-hant"))]
pub use self::tables::ZH_HANT_TABLE;
#[cfg(any(feature = "mediawiki-tw", feature = "opencc-tw"))]
pub use self::tables::ZH_HANT_TW_TABLE;
pub use self::tables::{
    expand_table, get_builtin_serialized_daac, get_builtin_store, get_builtin_table, Table,
    ZH_TABLE,
};
#[cfg(any(feature = "mediawiki-cn", feature = "opencc-cn"))]
pub use self::tables::{ZH_HANS_CN_TABLE, ZH_HANS_MY_TABLE, ZH_HANS_SG_TABLE};
#[cfg(any(feature = "mediawiki-hk", feature = "opencc-hk"))]
pub use self::tables::{ZH_HANT_HK_TABLE, ZH_HANT_MO_TABLE};
pub use self::variant::Variant;

pub const ENABLED_TARGET_VARIANTS: &[Variant] = &[
    Variant::Zh,
    #[cfg(any(feature = "mediawiki-cn", feature = "opencc-cn"))]
    Variant::ZhCN,
    #[cfg(any(feature = "mediawiki-cn", feature = "opencc-cn"))]
    Variant::ZhSG,
    #[cfg(any(feature = "mediawiki-cn", feature = "opencc-cn"))]
    Variant::ZhMY,
    #[cfg(any(feature = "mediawiki-tw", feature = "opencc-tw"))]
    Variant::ZhTW,
    #[cfg(any(feature = "mediawiki-hk", feature = "opencc-hk"))]
    Variant::ZhHK,
    #[cfg(any(feature = "mediawiki-hk", feature = "opencc-hk"))]
    Variant::ZhMO,
    #[cfg(any(feature = "mediawiki-hans", feature = "opencc-hans"))]
    Variant::ZhHans,
    #[cfg(any(feature = "mediawiki-hant", feature = "opencc-hant"))]
    Variant::ZhHant,
];

/// Helper function for general conversion using built-in converters.
///
/// Built-in converters are pre-built, lazily loaded and cached for later use. For fine-grained
/// control and custom conversion rules, check [`ZhConverter`] and [`ZhConverterBuilder`].
///
/// With the `cjk-compat` feature (on by default), input is first passed through
/// [`normalize_cjk_compat()`]; [`ZhConverter`] itself never normalizes.
#[inline(always)]
pub fn zhconv(text: &str, target: Variant) -> String {
    #[cfg(feature = "cjk-compat")]
    let text: &str = &normalize_cjk_compat(text);
    get_builtin_converter(target).convert(text)
}

/// Helper function for general conversion, activating MediaWiki conversion syntax support.
///
/// It function share the same built-in conversion converters as [`zhconv`](#method.zhconv), but
/// additionally supports conversion rules in MediaWiki syntax.
///
/// # Note
/// The implementation scans the input text at first to extract possible global rules like
/// `-{H|FOO BAR}-`.
/// If there are no global rules, the overall time complexity is `O(n + n)`.
/// Otherwise, the overall time complexity may degrade to `O(n + n * m)` in the worst case, where
/// `n` is input text length and `m` is the maximum lengths of source words in conversion rulesets.
/// In case global rules support are not expected, it is better to use
/// `get_builtin_converter(target).convert_as_wikitext_basic(text)` instead, which incurs no extra
/// overhead.
///
/// With the `cjk-compat` feature (on by default), text is first normalized with
/// [`normalize_cjk_compat()`] (conversion rules in `-{…}-` blocks are skipped).
///
// /// Different from the implementation of MediaWiki, this crate use a automaton which makes it
// /// infeasible to mutate global rules during converting. So the function always searches the text
// /// for global rules such as `-{H|FOO BAR}-` in the first pass. If such rules exists, it build a
// /// new converter from the scratch with built-in conversion tables, which **takes extra time**.
// /// Otherwise, it just picks a built-in converter. Then it converts the text with the chosen
// /// converter during when non-global rules are parsed and applied.
///
/// For fine-grained control and custom conversion rules, check [`ZhConverterBuilder`].
///
/// Although it is designed to replicate the behavior of the MediaWiki implementation, it is not
/// fully compliant.
pub fn zhconv_mw(text: &str, target: Variant) -> String {
    let mut output = String::with_capacity(text.len());
    // Annotated: a bare `Some(normalize_cjk_compat)` binding would keep the
    // fn-item type and fail against the pointer parameter below (E0308).
    #[cfg(feature = "cjk-compat")]
    let preprocess: Option<for<'a> fn(&'a str) -> std::borrow::Cow<'a, str>> =
        Some(normalize_cjk_compat);
    #[cfg(not(feature = "cjk-compat"))]
    let preprocess: Option<for<'a> fn(&'a str) -> std::borrow::Cow<'a, str>> = None;
    get_builtin_converter(target).convert_to_as_wikitext(
        text,
        &mut output,
        &mut None,
        true,
        true,
        preprocess,
    );
    output
}

/// Determine whether the given text looks like Simplified Chinese over Traditional Chinese.
///
/// Equivalent to `is_hans_confidence(text) > 0.5`.
#[cfg(all(
    any(feature = "mediawiki-hant", feature = "opencc-hant",),
    any(feature = "mediawiki-hans", feature = "opencc-hans")
))]
pub fn is_hans(text: &str) -> bool {
    is_hans_confidence(text) > 0.5
}

/// Determine whether the given text looks like Simplified Chinese over Traditional Chinese.
///
/// The return value is a real number in the range `[0, 1]` (inclusive) that indicates
/// confidence level. A value close to 1 indicate high confidence. A value close to 0
/// indicates low confidence. `0.5` indicates undeterminable (half-half).
/// If there is no enough input, `NaN` is returned.
#[cfg(all(
    any(feature = "mediawiki-hant", feature = "opencc-hant",),
    any(feature = "mediawiki-hans", feature = "opencc-hans")
))]
pub fn is_hans_confidence(text: &str) -> f32 {
    // TODO: normalize compat input first (cf. `normalize_cjk_compat`)? Compat
    // chars match neither table the same way, skewing both scores — but they
    // are ~absent in practice, and normalization may incur heap allocation.
    let non_hant_score = ZH_TO_HANT_CONVERTER.count_replaced(text) as f32;
    let non_hans_score = ZH_TO_HANS_CONVERTER.count_replaced(text) as f32;
    // let mut ratio = if non_hans_score == 0 {
    //     f32::MAX
    // } else {
    //     non_hant_score as f32 / non_hans_score as f32
    // } - 1.0;
    // if ratio < 0.0 {
    //     ratio = -(1.0 / (ratio + 1.0) - 1.0);
    // }
    // 1f32 / (1f32 + E.powf(-ratio))
    non_hant_score / (non_hans_score + non_hant_score)
}

/// Determine the Chinese variant of the input text.
///
/// # Limitations
/// Since the built-in conversion tables does not have actual rules specific to `zh-SG` / `zh-MO` /
/// `zh-MY`, they would never be returned.
///
/// The accuracy has not been assessed. Avoid relying on this for serious purposes.
#[cfg(all(
    any(feature = "mediawiki-hant", feature = "opencc-hant"),
    any(feature = "mediawiki-tw", feature = "opencc-tw"),
    any(feature = "mediawiki-hk", feature = "opencc-hk"),
    any(feature = "mediawiki-hans", feature = "opencc-hans"),
    any(feature = "mediawiki-cn", feature = "opencc-cn")
))]
pub fn infer_variant(text: &str) -> Variant {
    infer_variant_confidence(text)[0].0
}

/// Determine the Chinese variant of the input text with confidence.
///
/// # Returns
/// An array of `(variant, confidence_level)`, in descendent order of `confidence_level`, where
/// `confidence_level` is in the range `[0, 1]` (inclusive). `NaN` is returned if there is no
/// enough input.
///
/// # Limitations
/// The returned `confidence_level` of script variants (`ZhHant` and `ZhHans`) are always greater
/// than region variants (`ZhTW`, `ZhCN` and `ZhHK`) with the current implementation.
///
/// The accuracy has not been assessed. Avoid relying on this for serious purposes.
// /// Note that, unlike [`is_hans_confidence`](is_hans_confidence), a `confidence_level` greater
// /// than `0.5` might not imply high enough likelihood.
#[cfg(all(
    any(feature = "mediawiki-hant", feature = "opencc-hant"),
    any(feature = "mediawiki-tw", feature = "opencc-tw"),
    any(feature = "mediawiki-hk", feature = "opencc-hk"),
    any(feature = "mediawiki-hans", feature = "opencc-hans"),
    any(feature = "mediawiki-cn", feature = "opencc-cn")
))]
pub fn infer_variant_confidence(text: &str) -> [(Variant, f32); 5] {
    // let total = text.len() as f32;
    let non_cn_score = ZH_TO_CN_CONVERTER.count_replaced(text) as f32;
    let non_tw_score = ZH_TO_TW_CONVERTER.count_replaced(text) as f32;
    let non_hk_score = ZH_TO_HK_CONVERTER.count_replaced(text) as f32;
    let non_hant_score = ZH_TO_HANT_CONVERTER.count_replaced(text) as f32;
    let non_hans_score = ZH_TO_HANS_CONVERTER.count_replaced(text) as f32;

    let total_score = non_cn_score + non_tw_score + non_hk_score - non_hant_score;
    // let region_total = non_cn_score + non_tw_score + non_hk_score - non_hant_score;
    // let script_total = non_hant_score + non_hans_score;
    let hans = (
        Variant::ZhHans,
        1f32 - non_hans_score.min(total_score) / total_score,
    );
    let hant = (
        Variant::ZhHant,
        1f32 - non_hant_score.min(total_score) / total_score,
    );
    let tw = (
        Variant::ZhTW,
        1f32 - non_tw_score.min(total_score) / total_score,
    );
    let cn = (
        Variant::ZhCN,
        1f32 - non_cn_score.min(total_score) / total_score,
    );
    let hk = (
        Variant::ZhHK,
        1f32 - non_hk_score.min(total_score) / total_score,
    );
    // if hk and tw cannot be distinguished, we prefer hant
    // we always prefer hans over cn, since we cannot really distinguish cn from hans with the
    // current implementation
    let mut confidence_map = if tw.1 == hk.1 {
        [hans, hant, tw, cn, hk]
    } else {
        [tw, hk, hant, hans, cn]
    };
    // let mut confidence_map = [(Variant::ZhCN, 1f32 - non_cn_score / region_total),(Variant::ZhTW, 1f32 - non_tw_score / region_total),(Variant::ZhHK, 1f32 - non_hk_score / region_total),(Variant::ZhHans,1f32 - non_hans_score / script_total),(Variant::ZhHant, 1f32 - non_hant_score / script_total)];
    // let mut confidence_map = [(Variant::ZhCN, non_cn_score),(Variant::ZhTW, non_tw_score),(Variant::ZhHK, non_hk_score),(Variant::ZhHans,non_hans_score),(Variant::ZhHant, non_hant_score), (Variant::Zh, total)];

    // let mut confidence_map = [
    //     (Variant::ZhCN, 1f32 - non_cn_score / total),
    //     (Variant::ZhTW, 1f32 - non_tw_score / total),
    //     (Variant::ZhHK, 1f32 - non_hk_score / total),
    //     (Variant::ZhHans, 1f32 - non_hans_score / total),
    //     (Variant::ZhHant, 1f32 - non_hant_score / total),
    // ];
    confidence_map.sort_by(|a, b| b.1.total_cmp(&a.1));
    confidence_map
}

/// A helper trait that truncates a str around a specified index in constant time (`O(1)`),
/// intended to be used with `is_hans` and etc.
pub trait TruncatedAround {
    /// Truncate a str around the given index in constant time (`O(1)`).
    ///
    /// This method is intended to be used together with other functions like `is_hans` and
    /// `infer_variant`, especially when dealing with large input texts that need to be processed
    /// efficiently while tolerating less accuracy.
    /// Note that this trait does not guarantee whether the truncation index is rounded up or down.
    ///
    /// # Examples
    ///
    /// ```
    /// # #[cfg(any(feature = "mediawiki", feature = "opencc"))]
    /// # {
    /// use zhconv::{TruncatedAround, is_hans};
    ///
    /// let s = "鵲飛空繞樹月輪殊未圓";
    /// assert_eq!(s.len(), 30);
    /// assert_eq!(s.truncated_around(15), "鵲飛空繞樹");
    /// assert_eq!(s.truncated_around(100), s);
    ///
    /// let ls = "鵲飛空繞樹月輪殊未圓".repeat(10_000); // long string
    /// let tls = ls.truncated_around(100 * 1024 + 123); // truncated to ~ 100KiB
    /// assert_eq!(is_hans(&ls), is_hans(&tls));
    /// # }
    // ```
    fn truncated_around(&self, index: usize) -> &Self;
}

impl TruncatedAround for str {
    fn truncated_around(&self, index: usize) -> &Self {
        // Ref: std::str::ceil_char_boundary
        if index >= self.len() {
            self
        } else {
            // Search up to `self.len()` inclusively: when `index` falls inside the
            // final multi-byte UTF-8 character, `self.len()` is the only valid ceiling
            // boundary and an exclusive range `index..upper_bound` would miss it.
            let upper_bound = Ord::min(index.saturating_add(4), self.len());
            for end in index..=upper_bound {
                if self.is_char_boundary(end) {
                    return &self[..end];
                }
            }
            unreachable!()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TruncatedAround;

    #[test]
    fn truncated_around_boundaries() {
        assert_eq!("".truncated_around(0), "");
        assert_eq!("".truncated_around(10), "");
        assert_eq!("abc".truncated_around(3), "abc");
        assert_eq!("abc".truncated_around(usize::MAX), "abc");

        // Trailing 2-byte UTF-8 char
        assert_eq!("é".truncated_around(1), "é");

        // Trailing 3-byte UTF-8 char
        assert_eq!("中".truncated_around(0), "");
        assert_eq!("中".truncated_around(1), "中");
        assert_eq!("中".truncated_around(2), "中");
        assert_eq!("中".truncated_around(3), "中");

        // Trailing 4-byte UTF-8 char
        assert_eq!("🎉".truncated_around(1), "🎉");
        assert_eq!("🎉".truncated_around(2), "🎉");
        assert_eq!("🎉".truncated_around(3), "🎉");
        assert_eq!("🎉".truncated_around(4), "🎉");

        // Mid-string ceiling boundary
        assert_eq!("鵲飛".truncated_around(1), "鵲");
    }
}
