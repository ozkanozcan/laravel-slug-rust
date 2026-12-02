use crate::options::SlugOptions;
use crate::transliterate::{Locale, transliterate};

/// Turns text into slugs with a fixed set of [`SlugOptions`].
///
/// ```
/// use laravel_slug::{Locale, SlugOptions, Slugifier};
///
/// let slugifier = Slugifier::new(SlugOptions::new().locale(Locale::Turkish).max_length(20));
///
/// assert_eq!(slugifier.slugify("İstanbul'da Çarşı Pazarı"), "istanbulda-carsi");
/// ```
#[derive(Debug, Clone, Default)]
pub struct Slugifier {
    options: SlugOptions,
}

impl Slugifier {
    /// A slugifier with these options.
    #[must_use]
    pub fn new(options: SlugOptions) -> Self {
        Self { options }
    }

    /// The options in use.
    #[must_use]
    pub fn options(&self) -> &SlugOptions {
        &self.options
    }

    /// Build a slug: replacements, transliteration, lowercase, separator, then the maximum length.
    ///
    /// The result can be empty when the text holds nothing a slug can be built from. Uniqueness is separate, see
    /// [`Slugifier::unique`](crate::Slugifier::unique).
    #[must_use]
    pub fn slugify(&self, text: &str) -> String {
        let slug = match &self.options.method {
            Some(method) => method(text, &self.options.separator),
            None => self.engine(text),
        };

        match self.options.max_length {
            Some(max) => self.truncate(&slug, max),
            None => slug,
        }
    }

    /// Build a slug from several values joined with a space, skipping empty ones. This is how several source fields
    /// become one slug.
    #[must_use]
    pub fn slugify_parts<I, S>(&self, parts: I) -> String
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let joined = parts
            .into_iter()
            .map(|part| part.as_ref().trim().to_owned())
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");

        self.slugify(&joined)
    }

    /// Whether `slug` is one of the reserved slugs (compared without regard to ASCII case).
    #[must_use]
    pub fn is_reserved(&self, slug: &str) -> bool {
        self.options
            .reserved
            .iter()
            .any(|reserved| reserved.eq_ignore_ascii_case(slug))
    }

    /// Cut `slug` to at most `max` characters. With `max_length_keep_words` a partly cut last word is dropped,
    /// unless the first word alone is longer than `max`, which is then cut hard. Trailing separators are removed.
    #[must_use]
    pub fn truncate(&self, slug: &str, max: usize) -> String {
        if slug.chars().count() <= max {
            return slug.to_owned();
        }

        let separator = self.options.separator.as_str();
        let end = slug.char_indices().nth(max).map_or(slug.len(), |(index, _)| index);
        let mut cut = slug[..end].to_owned();

        if self.options.max_length_keep_words
            && !separator.is_empty()
            && !slug[end..].starts_with(separator)
            && let Some(position) = cut.rfind(separator)
        {
            cut.truncate(position);
        }

        while !separator.is_empty() && cut.ends_with(separator) {
            cut.truncate(cut.len() - separator.len());
        }

        cut
    }

    fn engine(&self, text: &str) -> String {
        let options = &self.options;
        let mut text = text.to_owned();

        for (from, to) in &options.replacements {
            if !from.is_empty() {
                text = text.replace(from.as_str(), to);
            }
        }

        let text = if options.transliterate {
            transliterate(&text, options.locale)
        } else {
            text
        };

        let mut words: Vec<String> = Vec::new();
        let mut word = String::new();

        for c in text.chars() {
            let keep = if options.transliterate {
                c.is_ascii_alphanumeric()
            } else {
                c.is_alphanumeric()
            };

            if keep {
                self.push_cased(&mut word, c);
            } else if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
        }

        if !word.is_empty() {
            words.push(word);
        }

        words.join(&options.separator)
    }

    fn push_cased(&self, word: &mut String, c: char) {
        if !self.options.lowercase {
            word.push(c);

            return;
        }

        if !self.options.transliterate && self.options.locale == Locale::Turkish {
            match c {
                'I' => return word.push('\u{0131}'),
                '\u{0130}' => return word.push('i'),
                _ => {}
            }
        }

        if c.is_ascii() {
            word.push(c.to_ascii_lowercase());

            return;
        }

        // `to_lowercase` turns U+0130 into `i` plus a combining dot, which is not a letter.
        word.extend(c.to_lowercase().filter(|lowered| *lowered != '\u{0307}'));
    }
}

/// Slugify `text` with the default options: ASCII, lowercase, `-` separator.
///
/// ```
/// assert_eq!(laravel_slug::slugify("Hello, World!"), "hello-world");
/// assert_eq!(laravel_slug::slugify("Çok Güzel Bir Gün"), "cok-guzel-bir-gun");
/// ```
#[must_use]
pub fn slugify(text: &str) -> String {
    Slugifier::default().slugify(text)
}

/// Slugify `text` with the given options.
#[must_use]
pub fn slugify_with(text: &str, options: &SlugOptions) -> String {
    Slugifier::new(options.clone()).slugify(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turkish() -> Slugifier {
        Slugifier::new(SlugOptions::new().locale(Locale::Turkish))
    }

    #[test]
    fn turkish_titles_become_ascii_slugs() {
        assert_eq!(turkish().slugify("Çok Güzel Bir Gün"), "cok-guzel-bir-gun");
        assert_eq!(turkish().slugify("İstanbul'un Işıkları"), "istanbulun-isiklari");
        assert_eq!(turkish().slugify("ĞÜŞİÖÇ ğüşıöç"), "gusioc-gusioc");
        assert_eq!(turkish().slugify("IŞIK İLE ışık"), "isik-ile-isik");
    }

    #[test]
    fn turkish_needs_no_locale_for_ascii_output() {
        assert_eq!(
            slugify("İstanbul Çağrı Şeker Öğüt Ğ ı"),
            "istanbul-cagri-seker-ogut-g-i"
        );
    }

    #[test]
    fn turkish_unicode_mode_lowercases_with_turkish_rules() {
        let slugifier = Slugifier::new(SlugOptions::new().locale(Locale::Turkish).transliterate(false));

        assert_eq!(slugifier.slugify("IŞIK İstanbul"), "ışık-istanbul");
    }

    #[test]
    fn unicode_mode_never_leaves_a_combining_dot() {
        let slugifier = Slugifier::new(SlugOptions::new().transliterate(false));

        assert_eq!(slugifier.slugify("İstanbul Café"), "istanbul-café");
    }

    #[test]
    fn german_digraphs_with_the_german_locale() {
        let slugifier = Slugifier::new(SlugOptions::new().locale(Locale::German));

        assert_eq!(
            slugifier.slugify("Über die Größe der Äpfel"),
            "ueber-die-groesse-der-aepfel"
        );
        assert_eq!(slugify("Über die Größe der Äpfel"), "uber-die-grosse-der-apfel");
    }

    #[test]
    fn cyrillic_and_common_latin() {
        assert_eq!(slugify("Привет, мир! Это Щука"), "privet-mir-eto-shchuka");
        assert_eq!(
            slugify("Crème Brûlée à la façon de Zoë"),
            "creme-brulee-a-la-facon-de-zoe"
        );
        assert_eq!(slugify("Łódź Ñandú Þórr"), "lodz-nandu-thorr");
    }

    #[test]
    fn separator_and_case_are_configurable() {
        let underscore = Slugifier::new(SlugOptions::new().separator("_"));
        let cased = Slugifier::new(SlugOptions::new().lowercase(false));

        assert_eq!(underscore.slugify("Hello  big -- World"), "hello_big_world");
        assert_eq!(cased.slugify("Hello World"), "Hello-World");
    }

    #[test]
    fn punctuation_only_gives_an_empty_slug() {
        assert_eq!(slugify("  !!! --- "), "");
        assert_eq!(slugify(""), "");
    }

    #[test]
    fn replacements_run_before_transliteration() {
        let slugifier = Slugifier::new(SlugOptions::new().replace("&", " and ").replace("@", " at "));

        assert_eq!(slugifier.slugify("Tom&Jerry @ Home"), "tom-and-jerry-at-home");
    }

    #[test]
    fn max_length_cuts_on_a_word_boundary_by_default() {
        let slugifier = Slugifier::new(SlugOptions::new().max_length(12));

        assert_eq!(slugifier.slugify("my source string"), "my-source");
        assert_eq!(slugifier.slugify("my source"), "my-source");
        assert_eq!(slugifier.slugify("my-source-xx"), "my-source-xx");
    }

    #[test]
    fn max_length_can_cut_through_a_word() {
        let slugifier = Slugifier::new(SlugOptions::new().max_length(12).max_length_keep_words(false));

        assert_eq!(slugifier.slugify("my source string"), "my-source-st");
    }

    #[test]
    fn max_length_cuts_exactly_at_a_word_end() {
        let slugifier = Slugifier::new(SlugOptions::new().max_length(9));

        assert_eq!(slugifier.slugify("my source string"), "my-source");
    }

    #[test]
    fn a_first_word_longer_than_the_limit_is_cut_hard() {
        let slugifier = Slugifier::new(SlugOptions::new().max_length(5));

        assert_eq!(slugifier.slugify("extraordinary day"), "extra");
    }

    #[test]
    fn a_trailing_separator_is_never_left_behind() {
        let slugifier = Slugifier::new(SlugOptions::new().max_length(3).max_length_keep_words(false));

        assert_eq!(slugifier.slugify("ab cd"), "ab");
    }

    #[test]
    fn reserved_words_are_detected_without_regard_to_case() {
        let slugifier = Slugifier::new(SlugOptions::new().reserved(["admin", "Create"]));

        assert!(slugifier.is_reserved("admin"));
        assert!(slugifier.is_reserved("create"));
        assert!(!slugifier.is_reserved("admins"));
    }

    #[test]
    fn a_custom_method_replaces_the_engine_but_not_the_length_limit() {
        let slugifier = Slugifier::new(
            SlugOptions::new()
                .max_length(6)
                .method(|text, separator| text.replace(' ', separator).to_uppercase()),
        );

        assert_eq!(slugifier.slugify("ab cd ef gh"), "AB-CD");
    }

    #[test]
    fn several_parts_are_joined_and_empty_ones_skipped() {
        let slugifier = Slugifier::default();

        assert_eq!(slugifier.slugify_parts(["Gün", "", "  ", "Işığı"]), "gun-isigi");
    }

    #[test]
    fn digits_survive() {
        assert_eq!(slugify("Top 10 Tips for 2026"), "top-10-tips-for-2026");
    }
}
