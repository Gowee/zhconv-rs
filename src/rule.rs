//! Structs and functions for processing conversion rule, as is defined in [ConverterRule.php](https://doc.wikimedia.org/mediawiki-core/master/php/ConverterRule_8php.html).
//!
//! **Note**: This module is not stable yet and just exposed for convenience. It might have
//! breaking changes at any time in violation of semver.

use std::collections::HashMap;
use std::convert::AsRef;
use std::fmt::{self, Display};
use std::iter::{self, Map};
use std::str::FromStr;

use regex::{Match, Matches};

use crate::utils::regex;
use crate::variant::{Variant, VariantMap};

/// A single rule used for language conversion, usually extracted from wikitext in the syntax `-{ }-`.
///
/// Ref: [ConverterRule.php](https://doc.wikimedia.org/mediawiki-core/master/php/ConverterRule_8php.html)
/// and [Help:高级字词转换语法](https://zh.wikipedia.org/wiki/Help:%E9%AB%98%E7%BA%A7%E5%AD%97%E8%AF%8D%E8%BD%AC%E6%8D%A2%E8%AF%AD%E6%B3%95)
/// (not fully compliant)
#[derive(Debug, Clone)]
pub struct ConvRule {
    pub(crate) action: Option<Action>,
    pub(crate) output: Option<Output>,
    pub(crate) conv: Option<Conv>,
    pub(crate) set_title: bool,
}

#[derive(Debug, Clone)]
pub struct ConvRuleWithVariant<'r> {
    rule: &'r ConvRule,
    variant: Variant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    Normal,
    VariantName(Variant),
    Description,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Action {
    Add,
    Remove,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum RuleError {
    InvalidFlag(char),
    InvalidConv,
    InvalidConvForTitle,
    InvalidVariant,
}

impl ConvRule {
    pub fn targeted(&self, target: Variant) -> ConvRuleWithVariant<'_> {
        ConvRuleWithVariant {
            rule: self,
            variant: target,
        }
    }

    pub fn into_conv_action(self) -> Option<ConvAction> {
        if let (Some(action), Some(conv)) = (self.action, self.conv) {
            Some(ConvAction(action, conv))
        } else {
            None
        }
    }

    /// Same as `from_str`, except that any unrecognized rule is treated as [`Conv::Asis`]
    pub fn from_str_infallible(s: &str) -> ConvRule {
        s.parse().unwrap_or_else(|_| ConvRule {
            action: None,
            output: Some(Output::Normal),
            conv: Some(Conv::Asis(s.to_owned())),
            set_title: false,
        })
    }
}

impl FromStr for ConvRule {
    type Err = RuleError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (flags, body) = s.find('|').map_or_else(
            || ("", s),
            |i| {
                let (first, last) = s.split_at(i);
                (first, &last[1..])
            },
        );
        let mut set_title = false;
        let mut action = None;
        let mut output = Some(Output::Normal);
        // Ref: https://github.com/wikimedia/mediawiki/blob/7bf779524ab1fd8e1d74f79ea4840564d48eea4d/includes/language/LanguageConverter.php#L158
        //  and https://github.com/wikimedia/mediawiki/blob/ec6fd491074a6ace5ccc7bc05b01c30512a5723d/includes/language/ConverterRule.php#L408
        //  (not fully compliant, especially for multi-flags cases)
        for flag in flags.chars() {
            match flag {
                '+' => action = Some(Action::Add),
                '-' => {
                    action = {
                        output = None;
                        Some(Action::Remove)
                    }
                }
                // no conv, just display the inner as-is
                'R' => {
                    return Ok(ConvRule {
                        action: None,
                        output: Some(Output::Normal),
                        conv: Some(Conv::Asis(body.to_owned())),
                        set_title: false,
                    });
                }
                // output the variant name of the context
                'N' => {
                    output = Some(Output::VariantName(
                        Variant::from_str(body).map_err(|_| RuleError::InvalidVariant)?,
                    ));
                }
                // Display the rule **D**escription
                'D' => {
                    output = Some(Output::Description);
                }
                // add a global rule without displaying anything (**H**idden)
                'H' => {
                    action = Some(Action::Add);
                    output = None;
                }
                // display as normal (by default)
                'S' => {}
                // add a global rule; A implies +S
                'A' => action = Some(Action::Add),
                // convert the title of some an article
                'T' => {
                    set_title = true;
                    output = None
                }
                unknown => return Err(RuleError::InvalidFlag(unknown)),
            }
        }
        let conv = if let Some(Output::VariantName(_)) = output {
            None
        } else {
            Some(Conv::from_str(body).map_err(|_| RuleError::InvalidConv)?)
        };
        if set_title
            && conv
                .as_ref()
                .and_then(|c| c.get_bid())
                .map(|b| !b.is_empty())
                != Some(true)
        {
            return Err(RuleError::InvalidConvForTitle);
        }
        Ok(Self {
            action,
            output,
            conv,
            set_title,
        })
    }
}

impl Display for ConvRuleWithVariant<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let rule = self.rule;
        match &rule.output {
            None => Ok(()),
            Some(Output::Normal) => write!(
                f,
                "{}",
                rule.conv
                    .as_ref()
                    .and_then(|c| c.get_text_by_target(self.variant))
                    .unwrap_or("") // MediaWiki would show: 在手动语言转换规则中检测到错误
            ),
            Some(Output::VariantName(variant)) => write!(f, "{}", variant.get_name()),
            Some(Output::Description) => {
                if let Some(conv) = rule.conv.as_ref() {
                    write!(f, "{}", conv)
                } else {
                    Ok(())
                }
            }
        }
    }
}

/// The inner of a [`ConvRule`] without flags and actions
///
/// A single `Conv` may consist of multiple uni-directional and/or bi-diretional mappings in any
/// order. e.g.,
/// uni-directional mapping: `巨集=>zh-cn:宏;`,
/// bi-directional mapping: `zh-hans:计算机; zh-hant:電腦;`,
/// mixed: `zh-hk:橘;zh-tw:芭樂;蘋果=>zh-cn:梨;`.
///
/// Or it can be an as-is text which prevents such text being converted by other rules. Typically,
/// it helps avoid over-conversion applied to surnames. Be noted that it might not be effective in
/// rare cases due to the leftmost-longest matching strategy.
#[derive(Debug, Clone)]
pub enum Conv {
    Asis(String),
    Map(ConvMap),
}

#[derive(Debug, Clone)]
pub struct ConvMap {
    pub bid: VariantMap<String>,
    pub unid: VariantMap<Vec<(String, String)>>,
}

impl Conv {
    #[inline]
    /// The text to display for the target variant
    pub fn get_text_by_target(&self, target: Variant) -> Option<&str> {
        use Conv::*;
        match self {
            Asis(s) => Some(s),
            Map(m) => m.bid.get_text_with_fallback(target),
        }
    }

    pub fn get_conv_pairs(&self, target: Variant) -> impl Iterator<Item = (&str, &str)> {
        let mut mit = self
            .as_map()
            .map(|m| {
                m.bid.get_conv_pairs(target).chain(
                    m.unid
                        .get_conv_pairs(target)
                        .iter()
                        .map(|(f, t)| (f.as_ref(), t.as_ref())),
                )
            })
            .into_iter()
            .flatten()
            .filter(|(f, _t)| !f.is_empty()); // filter out emtpy froms that troubles AC
        let mut maybe_asis = self
            .as_asis()
            .filter(|s| !s.is_empty())
            .map(|s| Some((s, s)));

        iter::from_fn(move || {
            if let Some(asis_yielding) = maybe_asis.as_mut() {
                asis_yielding.take()
            } else {
                mit.next()
            }
        })
    }

    pub fn as_asis(&self) -> Option<&str> {
        use Conv::*;
        match self {
            Asis(s) => Some(s.as_ref()),
            _ => None,
        }
    }

    pub fn as_map(&self) -> Option<&ConvMap> {
        use Conv::*;
        match self {
            Map(m) => Some(m),
            _ => None,
        }
    }

    /// Get the inner bi-directional map, if any.
    ///
    /// Typically intended to be used by [`PageRules`](crate::pagerules::PageRules) to extract the
    /// map for a page title (e.g. `-{T|zh:黑;zh-cn:白}-`).
    pub fn get_bid(&self) -> Option<&VariantMap<String>> {
        self.as_map().map(|m| &m.bid)
    }

    /// Same as `from_str`, except that any unrecognized conv is treated as [`Conv::Asis`]
    pub fn from_str_infallible(s: &str) -> Conv {
        s.parse().unwrap_or_else(|_| Conv::Asis(s.to_owned()))
    }
}

impl Display for Conv {
    fn fmt(&self, fmt: &mut fmt::Formatter) -> fmt::Result {
        use Conv::*;
        match self {
            Asis(s) => write!(fmt, "{}", s),
            Map(m) => {
                write!(fmt, "{}{}", m.bid, m.unid)
            }
        }
    }
}

impl FromStr for Conv {
    type Err = ();

    #[allow(clippy::needless_as_bytes)]
    fn from_str(s: &str) -> Result<Conv, Self::Err> {
        let s = s.trim();
        // Empty input parses to an empty `Conv::Map`. Falling through without an explicit
        // early return achieves this because the loop below iterates over an empty string.
        let mut bid = HashMap::new();
        let mut unid = HashMap::new();
        // TODO: implement a clean iterator instead
        let mut parse_single = |s: &str| -> Result<(), Self::Err> {
            if s.trim().is_empty() {
                return Ok(());
            }
            // Match MediaWiki's ConverterRule::parseRules(): split on ':' first so
            // '=>' inside a target value (e.g. `zh-cn:a=>b`) stays literal, then
            // split the header on '=>' for unidirectional (`from=>variant:to`) rules.
            let (head, to) = s.split_once(':').ok_or(())?;
            if let Some((from, variant)) = head.split_once("=>") {
                let from = from.trim();
                if from.is_empty() {
                    return Err(()); // e.g. `=>zh:foobar` or ` =>zh:foobar`
                }
                let variant = variant.trim().parse::<Variant>().map_err(|_| ())?;
                unid.entry(variant)
                    .or_insert_with(Vec::new)
                    .push((from.to_owned(), to.to_owned()));
            } else {
                let variant = head.trim().parse::<Variant>().map_err(|_| ())?;
                bid.insert(variant, to.to_owned());
            }
            Ok(())
        };
        let mut i = 0;
        let mut ampersand = None; // handle entity escape
        for (j, &c) in s.as_bytes().iter().enumerate() {
            match c {
                b'&' => {
                    ampersand = Some(j);
                    // if ampersand, the new & is the new start
                }
                b';' => {
                    // Semicolon terminates an HTML entity (e.g. `&amp;`, `&#59;`);
                    // `take()` clears `ampersand` so trailing alphanumerics do not
                    // mask the next real rule separator ';'.
                    if let Some(amp) = ampersand.take() {
                        if j - amp > 1 {
                            continue;
                        }
                    }
                    parse_single(&s[i..j])?;
                    i = j + 1;
                }
                _ => {
                    if ampersand.is_some() & !(b'#' == c || char::from(c).is_ascii_alphanumeric()) {
                        ampersand = None;
                    }
                }
            }
        }
        if i != s.as_bytes().len() && parse_single(&s[i..]).is_err() {
            if bid.is_empty() && unid.is_empty() {
                return Ok(Conv::Asis(s.to_owned()));
            } else {
                return Err(());
                // Or we just discard this part?
            }
        }
        Ok(Conv::Map(ConvMap {
            bid: bid.into(),
            unid: unid.into(),
        }))
    }
}

/// A `([Action], [Conv])` pair with some helper methods
#[derive(Debug, Clone)]
pub struct ConvAction(Action, Conv);

impl ConvAction {
    pub fn is_add(&self) -> bool {
        self.0 == Action::Add
    }

    pub fn is_remove(&self) -> bool {
        self.0 == Action::Remove
    }

    pub fn as_conv(&self) -> &Conv {
        &self.1
    }
}

impl AsRef<Conv> for ConvAction {
    fn as_ref(&self) -> &Conv {
        &self.1
    }
}

/// Extract rules in wikitext.
pub fn extract_rules<'s>(
    text: &'s str,
) -> Map<Matches<'static, 's>, impl FnMut(Match<'s>) -> Result<ConvRule, RuleError>> {
    // note: the regex works a little differently from the parser in converter
    let pat_rule = regex!(r"-\{.+?\}-");
    pat_rule.find_iter(text).map(|m| {
        let rule = m.as_str();
        ConvRule::from_str(&rule[2..rule.len() - 2])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pagerules::PageRules;

    #[test]
    fn empty_unid_source_does_not_panic() {
        for input in ["=>zh-cn:a", " =>zh-cn:a", "=>"] {
            let conv = Conv::from_str(input).expect("falls back to Asis");
            assert_eq!(conv.as_asis(), Some(input.trim()));
        }
        assert!(Conv::from_str("zh-cn:a;=>zh-cn:b").is_err());
        assert!(Conv::from_str("zh-cn:a; =>zh-cn:b").is_err());

        for invalid in ["X|foo", "T|foo", "H|zh-cn:a;=>zh-cn:b"] {
            assert!(ConvRule::from_str(invalid).is_err());
            let fallback = ConvRule::from_str_infallible(invalid);
            assert!(!fallback.set_title);
            assert_eq!(
                fallback.conv.as_ref().and_then(Conv::as_asis),
                Some(invalid)
            );
        }
        assert!(!ConvRule::from_str_infallible("H|=>zh-cn:a").set_title);
        let _ = PageRules::from_str("text -{H|=>zh-cn:a}- -{zh-cn:a;=>zh-cn:b}-");
    }

    #[test]
    fn split_colon_before_arrow_and_trim_from() {
        let conv = Conv::from_str("zh-cn:a=>b").unwrap();
        let map = conv.as_map().expect("expected Conv::Map");
        assert_eq!(map.bid.get_text(Variant::ZhCN), Some("a=>b"));
        assert!(map.unid.is_empty());

        let conv = Conv::from_str("zh-cn:a=>zh-tw:b").unwrap();
        let map = conv.as_map().expect("expected Conv::Map");
        assert_eq!(map.bid.get_text(Variant::ZhCN), Some("a=>zh-tw:b"));
        assert!(map.unid.is_empty());

        let conv = Conv::from_str("zh-hk:橘; zh-tw:芭樂; 蘋果=>zh-cn:梨;").unwrap();
        let map = conv.as_map().expect("expected Conv::Map");
        assert_eq!(
            map.unid.get_conv_pairs(Variant::ZhCN),
            &[("蘋果".to_owned(), "梨".to_owned())]
        );

        let conv = Conv::from_str(" 蘋果 =>zh-cn:梨").unwrap();
        let map = conv.as_map().expect("expected Conv::Map");
        assert_eq!(
            map.unid.get_conv_pairs(Variant::ZhCN),
            &[("蘋果".to_owned(), "梨".to_owned())]
        );
    }

    #[cfg(any(feature = "mediawiki-cn", feature = "opencc-cn"))]
    #[test]
    fn zhconv_mw_empty_unid_source_regression() {
        assert_eq!(
            crate::zhconv_mw("text -{H|=>zh-cn:a}- text", Variant::ZhCN),
            "text  text"
        );
        assert_eq!(
            crate::zhconv_mw("text -{=>zh-cn:a}- text", Variant::ZhCN),
            "text =>zh-cn:a text"
        );
        assert_eq!(
            crate::zhconv_mw("text -{zh-cn:a;=>zh-cn:b}- text", Variant::ZhCN),
            "text zh-cn:a;=>zh-cn:b text"
        );
        assert_eq!(
            crate::zhconv_mw("hello world-{H|zh-cn:a; =>zh-cn:b}-", Variant::ZhCN),
            "hello worldH|zh-cn:a; =>zh-cn:b"
        );
    }

    #[test]
    fn html_entity_resets_ampersand_state() {
        let conv = Conv::from_str("zh-cn:a&amp;b;zh-tw:c").unwrap();
        let map = conv.as_map().expect("expected Conv::Map");
        assert_eq!(map.bid.get_text(Variant::ZhCN), Some("a&amp;b"));
        assert_eq!(map.bid.get_text(Variant::ZhTW), Some("c"));

        let conv = Conv::from_str("zh-cn:a&#59;b;zh-tw:c").unwrap();
        let map = conv.as_map().expect("expected Conv::Map");
        assert_eq!(map.bid.get_text(Variant::ZhCN), Some("a&#59;b"));
        assert_eq!(map.bid.get_text(Variant::ZhTW), Some("c"));

        let conv = Conv::from_str("zh-cn:&amp;&lt;;zh-tw:c").unwrap();
        let map = conv.as_map().expect("expected Conv::Map");
        assert_eq!(map.bid.get_text(Variant::ZhCN), Some("&amp;&lt;"));
        assert_eq!(map.bid.get_text(Variant::ZhTW), Some("c"));

        let conv = Conv::from_str("zh-cn:a&;zh-tw:b;zh-hk:c").unwrap();
        let map = conv.as_map().expect("expected Conv::Map");
        assert_eq!(map.bid.get_text(Variant::ZhCN), Some("a&"));
        assert_eq!(map.bid.get_text(Variant::ZhTW), Some("b"));
        assert_eq!(map.bid.get_text(Variant::ZhHK), Some("c"));
    }

    #[test]
    fn empty_asis_yields_no_conv_pairs() {
        let conv = Conv::Asis(String::new());
        assert!(conv.get_conv_pairs(Variant::ZhCN).next().is_none());
        assert_eq!(conv.get_text_by_target(Variant::ZhCN), Some(""));
    }
}
