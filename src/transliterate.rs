//! Transliteration of text to ASCII, with per-language rules.
//!
//! General Latin, Greek, CJK and other scripts go through the `deunicode` tables. Turkish, German, Danish and
//! Cyrillic are handled here first because the right answer depends on the language:
//!
//! | Locale | Examples |
//! | --- | --- |
//! | [`Locale::Default`] | `ä` is `a`, `ö` is `o`, `ß` is `ss`, `ж` is `zh`, `г` is `g` |
//! | [`Locale::Turkish`] | `ç ğ ı İ ö ş ü` become `c g i I o s u` |
//! | [`Locale::German`] | `ä ö ü ß` become `ae oe ue ss` |
//! | [`Locale::Danish`] (and Norwegian) | `æ ø å` become `ae oe aa` |
//! | [`Locale::Ukrainian`] | `г` is `h`, `и` is `y`, `ї` is `yi` |
//!
//! Transliteration happens **before** lowercasing. Lowercasing first would turn `İ` into `i` plus a combining dot
//! (Rust follows the Unicode default), which is not what a slug wants.

use std::fmt;
use std::str::FromStr;

use crate::error::UnknownLocale;

/// The language rules used when transliterating.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Locale {
    /// Language-neutral rules. Already correct for Turkish letters and Russian Cyrillic.
    #[default]
    Default,
    /// Turkish: dotted and dotless i, plus explicit `ç ğ ö ş ü`.
    Turkish,
    /// German: `ä ö ü` become `ae oe ue`.
    German,
    /// Danish and Norwegian: `æ ø å` become `ae oe aa`.
    Danish,
    /// Ukrainian Cyrillic: `г` is `h`.
    Ukrainian,
}

impl Locale {
    /// The short code used in configuration.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Turkish => "tr",
            Self::German => "de",
            Self::Danish => "da",
            Self::Ukrainian => "uk",
        }
    }
}

impl fmt::Display for Locale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl FromStr for Locale {
    type Err = UnknownLocale;

    /// Parses `tr`, `tr-TR`, `tr_TR`, `turkish`, `de`, `da`, `nb`, `nn`, `no`, `uk`, `default` and a few neutral
    /// codes such as `en` and `ru`.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let lowered = value.trim().to_ascii_lowercase();
        let code = lowered.split(['-', '_']).next().unwrap_or_default();

        match code {
            "" | "default" | "auto" | "none" | "en" | "ru" | "fr" | "es" | "it" | "pt" | "pl" | "sv" => {
                Ok(Self::Default)
            }
            "tr" | "turkish" => Ok(Self::Turkish),
            "de" | "german" => Ok(Self::German),
            "da" | "nb" | "nn" | "no" | "danish" | "norwegian" => Ok(Self::Danish),
            "uk" | "ukrainian" => Ok(Self::Ukrainian),
            _ => Err(UnknownLocale(value.to_owned())),
        }
    }
}

/// Transliterate `text` to ASCII. Characters without an ASCII form become a space.
///
/// Apostrophes and quote-like marks are dropped so `don't` becomes `dont` and not `don t`.
///
/// ```
/// use laravel_slug::{Locale, transliterate};
///
/// assert_eq!(transliterate("Çağrı İşçi Ğ", Locale::Turkish), "Cagri Isci G");
/// assert_eq!(transliterate("Müller Straße", Locale::German), "Mueller Strasse");
/// ```
#[must_use]
pub fn transliterate(text: &str, locale: Locale) -> String {
    let mut out = String::with_capacity(text.len());

    for c in text.chars() {
        push(&mut out, c, locale);
    }

    out
}

fn push(out: &mut String, c: char, locale: Locale) {
    if c.is_ascii() {
        if c != '\'' && c != '`' {
            out.push(c);
        }

        return;
    }

    if matches!(c, '\u{2019}' | '\u{2018}' | '\u{02BC}' | '\u{02BB}' | '\u{00B4}') {
        return;
    }

    if let Some(mapped) = special(c, locale) {
        out.push_str(mapped);

        return;
    }

    if ('\u{0400}'..='\u{04FF}').contains(&c)
        && let Some(mapped) = cyrillic(c, locale)
    {
        out.push_str(&mapped);

        return;
    }

    match deunicode::deunicode_char(c) {
        Some(mapped) => out.push_str(mapped),
        None => out.push(' '),
    }
}

/// Locale-specific Latin letters, in both cases.
fn special(c: char, locale: Locale) -> Option<&'static str> {
    match locale {
        Locale::Turkish => match c {
            'ç' => Some("c"),
            'Ç' => Some("C"),
            'ğ' => Some("g"),
            'Ğ' => Some("G"),
            'ı' => Some("i"),
            'İ' => Some("I"),
            'ö' => Some("o"),
            'Ö' => Some("O"),
            'ş' => Some("s"),
            'Ş' => Some("S"),
            'ü' => Some("u"),
            'Ü' => Some("U"),
            'â' => Some("a"),
            'Â' => Some("A"),
            'î' => Some("i"),
            'Î' => Some("I"),
            'û' => Some("u"),
            'Û' => Some("U"),
            _ => None,
        },
        Locale::German => match c {
            'ä' => Some("ae"),
            'Ä' => Some("Ae"),
            'ö' => Some("oe"),
            'Ö' => Some("Oe"),
            'ü' => Some("ue"),
            'Ü' => Some("Ue"),
            'ß' => Some("ss"),
            '\u{1E9E}' => Some("SS"),
            _ => None,
        },
        Locale::Danish => match c {
            'æ' => Some("ae"),
            'Æ' => Some("Ae"),
            'ø' => Some("oe"),
            'Ø' => Some("Oe"),
            'å' => Some("aa"),
            'Å' => Some("Aa"),
            'ä' => Some("ae"),
            'Ä' => Some("Ae"),
            'ö' => Some("oe"),
            'Ö' => Some("Oe"),
            _ => None,
        },
        Locale::Default | Locale::Ukrainian => None,
    }
}

/// Cyrillic (Russian, Ukrainian, Belarusian, Serbian, Macedonian) to Latin. The soft and hard signs are dropped, so
/// `Ольга` is `Olga` and not `Ol'ga`.
fn cyrillic(c: char, locale: Locale) -> Option<String> {
    let upper = c.is_uppercase();
    let lower = c.to_lowercase().next()?;

    let mapped = match (locale, lower) {
        (Locale::Ukrainian, 'г') => "h",
        (Locale::Ukrainian, 'и') => "y",
        (Locale::Ukrainian, 'й') => "y",
        (_, 'а') => "a",
        (_, 'б') => "b",
        (_, 'в') => "v",
        (_, 'г') => "g",
        (_, 'ґ') => "g",
        (_, 'д') => "d",
        (_, 'ђ') => "dj",
        (_, 'ѓ') => "gj",
        (_, 'е') => "e",
        (_, 'ё') => "yo",
        (_, 'є') => "ye",
        (_, 'ж') => "zh",
        (_, 'з') => "z",
        (_, 'ѕ') => "dz",
        (_, 'и') => "i",
        (_, 'і') => "i",
        (_, 'ї') => "yi",
        (_, 'й') => "y",
        (_, 'ј') => "j",
        (_, 'к') => "k",
        (_, 'л') => "l",
        (_, 'љ') => "lj",
        (_, 'м') => "m",
        (_, 'н') => "n",
        (_, 'њ') => "nj",
        (_, 'о') => "o",
        (_, 'п') => "p",
        (_, 'р') => "r",
        (_, 'с') => "s",
        (_, 'т') => "t",
        (_, 'ћ') => "c",
        (_, 'ќ') => "kj",
        (_, 'у') => "u",
        (_, 'ў') => "u",
        (_, 'ф') => "f",
        (_, 'х') => "kh",
        (_, 'ц') => "ts",
        (_, 'ч') => "ch",
        (_, 'џ') => "dz",
        (_, 'ш') => "sh",
        (_, 'щ') => "shch",
        (_, 'ъ' | 'ь') => "",
        (_, 'ы') => "y",
        (_, 'э') => "e",
        (_, 'ю') => "yu",
        (_, 'я') => "ya",
        _ => return None,
    };

    if upper {
        let mut chars = mapped.chars();

        return Some(match chars.next() {
            Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
            None => String::new(),
        });
    }

    Some(mapped.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_letters_become_their_ascii_form() {
        assert_eq!(transliterate("çğıİöşü", Locale::Turkish), "cgiIosu");
        assert_eq!(transliterate("ÇĞIİÖŞÜ", Locale::Turkish), "CGIIOSU");
        assert_eq!(transliterate("çğıİöşü", Locale::Default), "cgiIosu");
    }

    #[test]
    fn german_uses_digraphs_only_with_the_german_locale() {
        assert_eq!(
            transliterate("Größe Äpfel Über", Locale::German),
            "Groesse Aepfel Ueber"
        );
        assert_eq!(transliterate("Größe Äpfel Über", Locale::Default), "Grosse Apfel Uber");
    }

    #[test]
    fn danish_uses_digraphs() {
        assert_eq!(transliterate("Blåbærgrød", Locale::Danish), "Blaabaergroed");
    }

    #[test]
    fn cyrillic_drops_the_signs_and_follows_the_locale() {
        assert_eq!(transliterate("Ольга Щука Съезд", Locale::Default), "Olga Shchuka Sezd");
        assert_eq!(transliterate("Привет мир", Locale::Default), "Privet mir");
        assert_eq!(transliterate("Гора", Locale::Default), "Gora");
        assert_eq!(transliterate("Гора Київ", Locale::Ukrainian), "Hora Kyyiv");
    }

    #[test]
    fn common_latin_accents_are_removed() {
        assert_eq!(
            transliterate("Café Crème Brûlée Ñandú Łódź", Locale::Default),
            "Cafe Creme Brulee Nandu Lodz"
        );
    }

    #[test]
    fn apostrophes_are_dropped_without_splitting_words() {
        assert_eq!(transliterate("don't it\u{2019}s", Locale::Default), "dont its");
    }

    #[test]
    fn unknown_characters_become_spaces() {
        assert_eq!(transliterate("a\u{E000}b", Locale::Default), "a b");
    }

    #[test]
    fn locales_parse_from_codes() {
        assert_eq!("tr".parse(), Ok(Locale::Turkish));
        assert_eq!("tr_TR".parse(), Ok(Locale::Turkish));
        assert_eq!("de-AT".parse(), Ok(Locale::German));
        assert_eq!("NB".parse(), Ok(Locale::Danish));
        assert_eq!("".parse(), Ok(Locale::Default));
        assert!("xx".parse::<Locale>().is_err());
    }
}
