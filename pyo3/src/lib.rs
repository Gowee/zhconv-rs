use std::fs::File;
use std::io::Read;
use std::str::FromStr;

// Doc originally drafted by ChatGPT; reviewed and cleaned up by MiniMax-M3 (2026-07-04).

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::PyString;

use pyo3_file::PyFileLikeObject;

use ::zhconv::{
    get_builtin_table, zhconv as zhconv_plain, zhconv_mw, Variant, ZhConverter as Converter,
    ZhConverterBuilder,
};

/// Convert text to a target Chinese variant using pre-built converters, which are loaded
/// automatically on demand.
///
/// If `wikitext` is `True` (default: `False`), the MediaWiki conversion syntax such as `-{foo...bar}-` is supported,
/// while performance may degrade. The implementation is not fully compliant with the MediaWiki
/// LanguageConverter system. Check the project's README for more info.
///
/// Supported target variants: zh, zh-Hant, zh-Hans, zh-TW, zh-HK, zh-MO, zh-CN, zh-SG, zh-MY.
#[pyfunction]
#[pyo3(signature = (text, target, /, wikitext=false))]
fn zhconv(py: Python<'_>, text: &str, target: &str, wikitext: Option<bool>) -> PyResult<String> {
    py.detach(move || {
        let target = Variant::from_str(target).map_err(|_e| {
            PyTypeError::new_err(format!("Unsupported target variant: {}", target))
        })?;
        let wikitext = wikitext.unwrap_or(false);
        Ok(if wikitext {
            zhconv_mw(text, target)
        } else {
            zhconv_plain(text, target)
        })
    })
}

/// converter(text) -> result
///
/// Convert text with the previously built converter. It is a callable object that behaves like a
/// plain function, returned by `make_converter`.
///
/// No CJK compatibility normalization is applied; call `normalize_cjk_compat()` first
/// on untrusted input that may contain compatibility ideographs.
#[pyclass]
struct ZhConverter(Converter<'static>);

#[pymethods]
impl ZhConverter {
    #[pyo3(signature = (text))]
    fn __call__(&self, py: Python<'_>, text: &str) -> String {
        py.detach(move || self.0.convert(text))
    }
}

/// Make a converter with custom conversion pairs, optionally based on a built-in ruleset
/// specified by the `base` target variant. Pairs can be an array of `(from, to)`, a file
/// path or a file-like object that consists of space-seperated pairs line by line.
///
/// The returned converter is a callable function of the type `ZhConverter`:
///
/// converter(text) -> result
///
/// Custom converters perform no CJK compatibility normalization; call
/// `normalize_cjk_compat()` first on untrusted input that may contain them.
#[pyfunction]
#[pyo3(signature = (base, pairs, /))]
fn make_converter(py: Python<'_>, base: Option<&str>, pairs: Py<PyAny>) -> PyResult<ZhConverter> {
    let base = match base {
        None | Some("") => Variant::Zh,
        Some(b) => Variant::from_str(b)
            .map_err(|_| PyTypeError::new_err(format!("Unsupported target variant: {}", b)))?,
    };
    let mut builder = ZhConverterBuilder::new()
        .target(base)
        .table(get_builtin_table(base));
    if let Ok(pairs) = pairs.extract::<Vec<(String, String)>>(py) {
        builder = builder.conv_pairs(pairs);
    } else {
        let mut text = String::new();

        if let Ok(string_ref) = pairs.downcast_bound::<PyString>(py) {
            // path
            let path = string_ref.to_string_lossy().to_string();
            File::open(path)?.read_to_string(&mut text)?;
        } else {
            // file-like
            PyFileLikeObject::with_requirements(pairs, true, false, false, false)?
                .read_to_string(&mut text)?;
        }

        for (i, line) in text.lines().map(|line| line.trim()).enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((from, to)) = line.split_once(char::is_whitespace) {
                let to = to.trim_start_matches(char::is_whitespace);
                builder = builder.conv_pairs([(from, to)]);
            } else {
                return Err(PyTypeError::new_err(format!(
                    "Invalid conversion rule at line {}: {}",
                    i + 1,
                    line
                )));
            }
        }
    };

    Ok(ZhConverter(builder.build()))
}

/// Normalize CJK compatibility ideographs to their standard forms.
///
/// Runs before conversion in `zhconv()`, but never inside custom converters,
/// so call it explicitly when using `make_converter()`.
///
/// ```python
/// from zhconv_rs import normalize_cjk_compat
/// assert normalize_cjk_compat("函數") == "函數"
/// assert normalize_cjk_compat("plain ascii") == "plain ascii"
/// ```
#[pyfunction]
#[pyo3(signature = (text, /))]
#[cfg(feature = "cjk-compat")]
fn normalize_cjk_compat(py: Python<'_>, text: &str) -> String {
    py.detach(move || ::zhconv::normalize_cjk_compat(text).into_owned())
}

/// Determine whether the given text is more likely in Simplified Chinese than Traditional Chinese.
#[pyfunction]
#[pyo3(signature = (text, /))]
#[cfg(all(
    any(feature = "mediawiki-hant", feature = "opencc-hant",),
    any(feature = "mediawiki-hans", feature = "opencc-hans")
))]
fn is_hans(text: &str) -> bool {
    ::zhconv::is_hans(text)
}

/// Determine the likelihood of the given text being in Simplified Chinese compared to Traditional
/// Chinese.
///
/// The return value is in the range of `[0, 1]`, where `0` indicates the text is completely in
/// Traditional Chinese, `1` indicates the text is completely in Simplified Chinese, and a value of
/// `0.5` suggests an equal proportion between the two variants. `NaN` is returned if there is not
/// enough text to determine.
#[pyfunction]
#[pyo3(signature = (text, /))]
#[cfg(all(
    any(feature = "mediawiki-hant", feature = "opencc-hant",),
    any(feature = "mediawiki-hans", feature = "opencc-hans")
))]
fn is_hans_confidence(text: &str) -> f32 {
    ::zhconv::is_hans_confidence(text)
}

/// Infer the Chinese character variant of the given text.
///
/// This function analyzes the text by counting matched source words with built-in converters to
/// determine which Chinese variant the text is most likely to be. Due to lack of rulesets, it
/// would never return `zh-MO`, `zh-SG`, or `zh-MY`.
///
/// The accuracy has not been assessed. Avoid relying on this for serious purposes.
#[pyfunction]
#[pyo3(signature = (text, /))]
#[cfg(all(
    any(feature = "mediawiki-hant", feature = "opencc-hant"),
    any(feature = "mediawiki-tw", feature = "opencc-tw"),
    any(feature = "mediawiki-hk", feature = "opencc-hk"),
    any(feature = "mediawiki-hans", feature = "opencc-hans"),
    any(feature = "mediawiki-cn", feature = "opencc-cn")
))]
fn infer_variant(text: &str) -> String {
    ::zhconv::infer_variant(text).to_string()
}

/// Infer the Chinese character variant of the given text with confidence levels.
///
/// The inferred variants are returned as a list of `(variant, confidence_level)` tuples, in
/// descending order of confidence. `confidence_level` is in `[0, 1]`, or `NaN` if there is not
/// enough text to analyze.
///
/// Due to lack of rulesets, the result will never include `zh-MO`, `zh-SG`, or `zh-MY`.
///
/// # Limitations
/// The confidence levels of script variants (`zh-Hant` and `zh-Hans`) are always greater than
/// those of region variants (`zh-TW`, `zh-CN` and `zh-HK`) with the current implementation.
///
/// The accuracy has not been assessed. Avoid relying on this for serious purposes.
#[pyfunction]
#[pyo3(signature = (text, /))]
#[cfg(all(
    any(feature = "mediawiki-hant", feature = "opencc-hant"),
    any(feature = "mediawiki-tw", feature = "opencc-tw"),
    any(feature = "mediawiki-hk", feature = "opencc-hk"),
    any(feature = "mediawiki-hans", feature = "opencc-hans"),
    any(feature = "mediawiki-cn", feature = "opencc-cn")
))]
fn infer_variant_confidence(text: &str) -> Vec<(String, f32)> {
    ::zhconv::infer_variant_confidence(text)
        .into_iter()
        .map(|(v, c)| (v.to_string(), c))
        .collect()
}

/// zhconv as in MediaWiki, oxidized with much more efficiency.
///
/// Convert with builtin rulesets:
/// ```python
/// from zhconv_rs import zhconv
/// assert zhconv("天干物燥 小心火烛", "zh-tw") == "天乾物燥 小心火燭"
/// assert zhconv("《-{zh-hans:三个火枪手;zh-hant:三劍客;zh-tw:三劍客}-》是亞歷山大·仲馬的作品。", "zh-cn", wikitext=True) == "《三个火枪手》是亚历山大·仲马的作品。"
/// assert zhconv("-{H|zh-cn:雾都孤儿;zh-tw:孤雛淚;zh-hk:苦海孤雛;zh-sg:雾都孤儿;zh-mo:苦海孤雛;}-《雾都孤儿》是查尔斯·狄更斯的作品。", "zh-tw", True) == "《孤雛淚》是查爾斯·狄更斯的作品。"
/// ```
///
/// Convert with custom rules:
/// ```python
/// from zhconv_rs import make_converter
/// assert make_converter(None, [("天", "地"), ("水", "火")])("甘肅天水") == "甘肅地火"
///
/// import io
/// convert = make_converter("zh-hans", io.StringIO("䖏 处\n罨畫 掩画"))
/// assert convert("秀州西去湖州近 幾䖏樓臺罨畫間") == "秀州西去湖州近 几处楼台掩画间"
///
/// Check if Simp/Trad
/// ```python
/// from zhconv_rs import is_hans, is_hans_confidence
/// text = "譬如鳥跡，空中現者，無有是處。"
/// assert not is_hans(text)
/// assert is_hans_confidence(text) < 0.5
/// ```
///
/// Determine the variant (experimental, low accuracy)
/// from zhconv_rs import infer_variant, infer_variant_confidence
/// text1 = "最後一班的電車落寞地駛過後 遠遠交叉路口的小紅燈熄了 但是一絮一絮濡濕了的凝固的霓虹 沾染了眼和眼之間矇矓的視覺"
/// assert infer_variant(text1).lower() in ["zh-tw", "zh-hant", "zh-hk"]
/// print(infer_variant_confidence(text1))
/// # [('zh-hant', 0.7272727489471436),
/// #   ('zh-tw', 0.7272727489471436),
/// #   ('zh-hk', 0.7272727489471436),
/// #   ('zh-hans', 0.27272725105285645),
/// #   ('zh-cn', 0.27272725105285645)]
/// text2 = "香港深受外來飲食文化影響。中環蘭桂坊、蘇豪區、灣仔及尖沙咀酒吧林立，而慕尼黑啤酒節更由1991年起每年於尖沙咀廣東道舉行；亦有不少從外地傳來的潮流飲食，如來自英國的奶茶、澳門的葡撻、台灣的珍珠奶茶、日本的壽司及美國的家鄉雞、意大利薄餅、甜品芝士蛋糕等。"
/// print(infer_variant_confidence(text1))
/// #[('zh-hant', 0.939393937587738),
/// #   ('zh-hk', 0.939393937587738),
/// #   ('zh-tw', 0.8484848737716675),
/// #   ('zh-hans', 0.15151512622833252),
/// #   ('zh-cn', 0.15151512622833252)]

#[pymodule]
fn zhconv_rs(_py: Python, m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(crate::zhconv, m)?)?;
    m.add_function(wrap_pyfunction!(crate::make_converter, m)?)?;
    #[cfg(feature = "cjk-compat")]
    m.add_function(wrap_pyfunction!(crate::normalize_cjk_compat, m)?)?;
    #[cfg(all(
        any(feature = "mediawiki-hant", feature = "opencc-hant",),
        any(feature = "mediawiki-hans", feature = "opencc-hans")
    ))]
    m.add_function(wrap_pyfunction!(crate::is_hans, m)?)?;
    #[cfg(all(
        any(feature = "mediawiki-hant", feature = "opencc-hant",),
        any(feature = "mediawiki-hans", feature = "opencc-hans")
    ))]
    m.add_function(wrap_pyfunction!(crate::is_hans_confidence, m)?)?;
    #[cfg(all(
        any(feature = "mediawiki-hant", feature = "opencc-hant"),
        any(feature = "mediawiki-tw", feature = "opencc-tw"),
        any(feature = "mediawiki-hk", feature = "opencc-hk"),
        any(feature = "mediawiki-hans", feature = "opencc-hans"),
        any(feature = "mediawiki-cn", feature = "opencc-cn")
    ))]
    m.add_function(wrap_pyfunction!(crate::infer_variant, m)?)?;
    #[cfg(all(
        any(feature = "mediawiki-hant", feature = "opencc-hant"),
        any(feature = "mediawiki-tw", feature = "opencc-tw"),
        any(feature = "mediawiki-hk", feature = "opencc-hk"),
        any(feature = "mediawiki-hans", feature = "opencc-hans"),
        any(feature = "mediawiki-cn", feature = "opencc-cn")
    ))]
    m.add_function(wrap_pyfunction!(crate::infer_variant_confidence, m)?)?;
    m.add_class::<ZhConverter>()?;
    Ok(())
}
