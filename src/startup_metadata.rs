//! Conservative flattening: execution metadata is never silently discarded.
use meta_signal_curriculum_nexus::{FrontMatterLines, FrontMatterRule, FrontMatterValue};
use sha2::{Digest, Sha256};
use signal_curriculum_nexus::{
    DescriptionFault, Edition, FrontmatterFault, FrontmatterKey, ModuleFault,
};

pub(crate) fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Reads the header/body boundary without interpreting execution metadata.
pub(crate) fn framed_source(source: &str) -> Result<(&str, &str), FrontmatterFault> {
    let (header, body) = match source.strip_prefix("---\n") {
        Some(rest) => rest
            .split_once("\n---\n")
            .ok_or(FrontmatterFault::Unterminated)?,
        None => ("", source),
    };
    if body.trim().is_empty() {
        return Err(FrontmatterFault::EmptyBody);
    }
    Ok((header, body))
}

pub(crate) fn instructions<'source>(
    source: &'source str,
    rules: &[FrontMatterRule],
) -> Result<&'source str, FrontmatterFault> {
    let (header, body) = framed_source(source)?;
    let mut keys = std::collections::BTreeSet::new();
    let mut continuation = false;
    for line in header.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            if continuation {
                continue;
            }
            return Err(FrontmatterFault::UnsupportedContinuation);
        }
        let (key, value) = line
            .split_once(':')
            .ok_or(FrontmatterFault::UnsupportedSyntax)?;
        if !keys.insert(key) {
            return Err(FrontmatterFault::DuplicateKey);
        }
        let rule = front_matter_rule(rules, key)
            .filter(|rule| match &rule.front_matter_value {
                FrontMatterValue::AnyValue => true,
                FrontMatterValue::OneOf(values) => values.iter().any(|kept| kept == value.trim()),
                FrontMatterValue::Edition => typed_edition(value).is_some(),
            })
            .ok_or_else(|| FrontmatterFault::UnsupportedKey(FrontmatterKey(key.to_owned())))?;
        continuation = rule.front_matter_lines == FrontMatterLines::Continued;
    }
    Ok(body)
}

fn front_matter_rule<'a>(rules: &'a [FrontMatterRule], key: &str) -> Option<&'a FrontMatterRule> {
    rules.iter().find(|rule| rule.front_matter_key.0 == key)
}

/// The optional edition is an identity field of the authored source, like
/// the declaration's number. Read it before indexing or resolving the module.
pub(crate) fn declared_edition(
    header: &str,
    rules: &[FrontMatterRule],
) -> Result<Option<Edition>, FrontmatterFault> {
    let mut editions = header
        .lines()
        .filter(|line| !line.starts_with([' ', '\t', '#']))
        .filter_map(|line| line.split_once(':'))
        .filter(|(key, _)| {
            front_matter_rule(rules, key)
                .is_some_and(|rule| rule.front_matter_value == FrontMatterValue::Edition)
        });
    let declaration = editions.next();
    if editions.next().is_some() {
        return Err(FrontmatterFault::DuplicateKey);
    }
    declaration
        .map(|(key, value)| {
            typed_edition(value)
                .ok_or_else(|| FrontmatterFault::UnsupportedKey(FrontmatterKey(key.into())))
        })
        .transpose()
}

/// Edition is a Datom carried in a YAML string scalar. A release without the
/// Datom codec cannot read this value (or a source's Datom declarations).
#[cfg(not(feature = "datom"))]
fn typed_edition(_: &str) -> Option<Edition> {
    None
}

#[cfg(feature = "datom")]
fn typed_edition(raw: &str) -> Option<Edition> {
    use crate::client::BudgetedActualizing;
    use crate::naming::bare_name;
    use datom_codec::Potential;

    let Ok(FrontMatterScalar::Quoted(value)) = FrontMatterScalar::parse(raw) else {
        return None;
    };
    let limit = i64::try_from(value.len()).ok()?;
    Potential::<Edition>::from(value.as_str())
        .actualize_with_limit(limit)
        .ok()
        .filter(|edition| bare_name(&edition.project.0) && bare_name(&edition.branch_name.0))
}

/// Empty means the source leaves placement to its explicit consumer contract.
pub(crate) fn declared_placement(source: &str) -> &str {
    source
        .strip_prefix("---\n")
        .and_then(|s| s.split_once("\n---\n"))
        .and_then(|(header, _)| {
            header
                .lines()
                .find_map(|line| line.strip_prefix("placement:").map(str::trim))
        })
        .unwrap_or("")
}

/// The bounded scalar forms used by authored frontmatter.
/// Quoted scalars occupy one line; plain continuation lines fold with spaces.
/// Description block scalars are decoded separately to preserve their lines.
enum FrontMatterScalar {
    Plain(String),
    Quoted(String),
}

trait FrontMatterScalarDecoding: Sized {
    fn parse(raw: &str) -> Result<Self, DescriptionFault>;
    fn plain_fragment(value: &str) -> &str;
    fn continue_with(&mut self, line: &str) -> Result<(), DescriptionFault>;
    fn into_text(self) -> String;
}

impl FrontMatterScalarDecoding for FrontMatterScalar {
    fn parse(raw: &str) -> Result<Self, DescriptionFault> {
        let value = raw.trim();
        let Some(quote) = value.chars().next().filter(|c| matches!(c, '\'' | '"')) else {
            if value.starts_with(['>', '|', '[', '{']) {
                return Err(DescriptionFault::BlockOrCollection);
            }
            return Ok(Self::Plain(Self::plain_fragment(value).to_owned()));
        };
        let mut characters = value[quote.len_utf8()..].char_indices().peekable();
        let mut decoded = String::new();
        while let Some((offset, character)) = characters.next() {
            if character == quote {
                if quote == '\'' && characters.peek().is_some_and(|(_, c)| *c == '\'') {
                    characters.next();
                    decoded.push('\'');
                    continue;
                }
                let suffix = &value[quote.len_utf8() + offset + character.len_utf8()..];
                if suffix.is_empty()
                    || (suffix.starts_with(char::is_whitespace)
                        && (suffix.trim().is_empty() || suffix.trim_start().starts_with('#')))
                {
                    return Ok(Self::Quoted(decoded));
                }
                return Err(DescriptionFault::TrailingTokens);
            }
            if quote == '"' && character == '\\' {
                let (_, escape) = characters
                    .next()
                    .ok_or(DescriptionFault::UnterminatedEscape)?;
                let escaped = match escape {
                    '0' => '\0',
                    'a' => '\u{7}',
                    'b' => '\u{8}',
                    't' | '\t' => '\t',
                    'n' => '\n',
                    'v' => '\u{b}',
                    'f' => '\u{c}',
                    'r' => '\r',
                    'e' => '\u{1b}',
                    ' ' => ' ',
                    '"' => '"',
                    '/' => '/',
                    '\\' => '\\',
                    'N' => '\u{85}',
                    '_' => '\u{a0}',
                    'L' => '\u{2028}',
                    'P' => '\u{2029}',
                    'x' | 'u' | 'U' => {
                        let width = match escape {
                            'x' => 2,
                            'u' => 4,
                            'U' => 8,
                            _ => unreachable!(),
                        };
                        let mut codepoint = 0_u32;
                        for _ in 0..width {
                            let (_, digit) = characters
                                .next()
                                .ok_or(DescriptionFault::ShortUnicodeEscape)?;
                            let digit = digit
                                .to_digit(16)
                                .ok_or(DescriptionFault::InvalidUnicodeEscape)?;
                            codepoint = codepoint
                                .checked_mul(16)
                                .and_then(|value| value.checked_add(digit))
                                .ok_or(DescriptionFault::InvalidUnicodeScalar)?;
                        }
                        char::from_u32(codepoint).ok_or(DescriptionFault::InvalidUnicodeScalar)?
                    }
                    _ => return Err(DescriptionFault::UnsupportedEscape),
                };
                decoded.push(escaped);
            } else {
                decoded.push(character);
            }
        }
        Err(DescriptionFault::UnterminatedQuote)
    }

    fn plain_fragment(value: &str) -> &str {
        let mut previous_is_space = true;
        for (offset, character) in value.char_indices() {
            if character == '#' && previous_is_space {
                return value[..offset].trim_end();
            }
            previous_is_space = character.is_whitespace();
        }
        value
    }

    fn continue_with(&mut self, line: &str) -> Result<(), DescriptionFault> {
        match self {
            Self::Plain(value) => {
                let fragment = Self::plain_fragment(line.trim());
                if !fragment.is_empty() {
                    if !value.is_empty() {
                        value.push(' ');
                    }
                    value.push_str(fragment);
                }
                Ok(())
            }
            Self::Quoted(_) => Err(DescriptionFault::ContinuedQuote),
        }
    }

    fn into_text(self) -> String {
        match self {
            Self::Plain(value) | Self::Quoted(value) => value,
        }
    }
}

/// Reads only the description scalar; other metadata retains its own validation.
/// Full-line comments and blank lines are ignored, and absent descriptions are empty.
pub(crate) fn description(source: &str) -> Result<String, ModuleFault> {
    let (header, _) = framed_source(source).map_err(ModuleFault::Frontmatter)?;
    let mut owner = None;
    let mut found: Option<FrontMatterScalar> = None;
    let mut lines = header.split('\n').peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            match owner {
                Some("description") => {
                    if let Some(description) = &mut found {
                        description
                            .continue_with(line)
                            .map_err(ModuleFault::Description)?;
                    }
                    continue;
                }
                Some(_) => continue,
                None => {
                    return Err(ModuleFault::Frontmatter(
                        FrontmatterFault::OrphanContinuation,
                    ));
                }
            }
        }
        let Some((key, raw)) = line.split_once(':') else {
            return Err(ModuleFault::Frontmatter(
                FrontmatterFault::UnsupportedSyntax,
            ));
        };
        owner = Some(key);
        if key != "description" {
            continue;
        }
        if found.is_some() {
            return Err(ModuleFault::Frontmatter(
                FrontmatterFault::DuplicateDescription,
            ));
        }
        found = Some(if raw.trim_start().starts_with(['>', '|']) {
            FrontMatterScalar::Quoted(
                crate::description_block::decode(raw, &mut lines)
                    .map_err(ModuleFault::Description)?,
            )
        } else {
            FrontMatterScalar::parse(raw).map_err(ModuleFault::Description)?
        });
    }
    Ok(found.map(FrontMatterScalar::into_text).unwrap_or_default())
}

#[cfg(all(test, feature = "datom"))]
mod tests {
    use super::*;

    #[test]
    fn edition_front_matter_is_optional_but_its_value_must_be_a_typed_edition() {
        let rules = [FrontMatterRule {
            front_matter_key: meta_signal_curriculum_nexus::FrontMatterKey("edition".into()),
            front_matter_lines: FrontMatterLines::SingleLine,
            front_matter_value: FrontMatterValue::Edition,
        }];
        assert_eq!(instructions("body\n", &rules), Ok("body\n"));
        for value in [
            r#""{ Nexus First Main }""#,
            "'{ Étoile Ninth branch-name }' # comment",
        ] {
            let source = format!("---\nedition: {value}\n---\nbody\n");
            assert_eq!(instructions(&source, &rules), Ok("body\n"), "{value}");
        }
        for value in [
            "",
            "Nexus",
            "None",
            r#""{ Nexus Tenth Main }""#,
            r#""{ Nexus Main }""#,
            r#""{ Nexus First Main Extra }""#,
            r#""[ Nexus First Main ]""#,
            r#""{ «» First Main }""#,
            r#""{ Nexus First «my branch» }""#,
            r#""{ «Ne\u0001xus» First Main }""#,
            r#""{ Nexus First «Ma\u007fin» }""#,
            "{ Nexus First Main }",
        ] {
            let source = format!("---\nedition: {value}\n---\nbody\n");
            assert_eq!(
                instructions(&source, &rules),
                Err(FrontmatterFault::UnsupportedKey(FrontmatterKey(
                    "edition".into()
                ))),
                "{value}"
            );
        }
    }
}
