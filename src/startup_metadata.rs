//! Conservative flattening: execution metadata is never silently discarded.
use sha2::{Digest, Sha256};
use signal_curriculum_nexus::{
    DescriptionFault, FrontmatterFault, FrontmatterKey, ModuleFault, VisibilityValue,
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Visibility {
    Start,
    Skill,
}

impl Visibility {
    pub(crate) fn from_header(header: &str) -> Result<Self, FrontmatterFault> {
        let mut fields = header
            .lines()
            .filter_map(|line| line.strip_prefix("visibility:"));
        let value = fields.next().map(str::trim);
        if fields.next().is_some() {
            return Err(FrontmatterFault::DuplicateVisibility);
        }
        match value {
            None | Some("start") => Ok(Self::Start),
            Some("skill") => Ok(Self::Skill),
            Some(other) => Err(FrontmatterFault::InvalidVisibility(VisibilityValue(
                other.to_owned(),
            ))),
        }
    }
}

pub(crate) fn instructions(source: &str) -> Result<&str, FrontmatterFault> {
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
        continuation = matches!(key, "description" | "dependencies");
        match key {
            "description" | "dependencies" | "module" | "role" | "loadedBy" | "readFrom" => (),
            "visibility" if matches!(value.trim(), "skill" | "start") => (),
            "placement" if matches!(value.trim(), "system" | "user" | "on-demand") => (),
            "user-only" | "disable-model-invocation"
                if matches!(value.trim(), "true" | "false") => {}
            "user-invocable" if value.trim() == "true" => (),
            _ => {
                return Err(FrontmatterFault::UnsupportedKey(FrontmatterKey(
                    key.to_owned(),
                )));
            }
        }
    }
    Ok(body)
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

/// The bounded scalar forms used by authored description frontmatter.
/// Quoted scalars occupy one line; plain continuation lines fold with spaces.
/// Block scalars are decoded separately, preserving their line structure.
enum DescriptionScalar {
    Plain(String),
    Quoted(String),
}

trait DescriptionScalarDecoding: Sized {
    fn parse(raw: &str) -> Result<Self, DescriptionFault>;
    fn plain_fragment(value: &str) -> &str;
    fn continue_with(&mut self, line: &str) -> Result<(), DescriptionFault>;
    fn into_text(self) -> String;
}

impl DescriptionScalarDecoding for DescriptionScalar {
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
    let mut found: Option<DescriptionScalar> = None;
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
            DescriptionScalar::Quoted(
                crate::description_block::decode(raw, &mut lines)
                    .map_err(ModuleFault::Description)?,
            )
        } else {
            DescriptionScalar::parse(raw).map_err(ModuleFault::Description)?
        });
    }
    Ok(found.map(DescriptionScalar::into_text).unwrap_or_default())
}
