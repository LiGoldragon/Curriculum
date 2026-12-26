//! The front matter of a module's source: `key: value` lines between two
//! `---` lines, read by the configured table. The table says which keys there
//! are, what each may hold, and which may go on over indented lines.

use crate::{datom, generated::Edition, kinds::Kinds};
use meta_signal_curriculum_nexus::{FrontMatterLines, FrontMatterRule, FrontMatterValue};
use signal_curriculum_nexus::{
    DescriptionFault, FrontmatterFault, FrontmatterKey, ModuleReference,
};

/// Each key a source writes, by its rule, with its value on one line.
pub struct FrontMatter<'rules>(Vec<(&'rules FrontMatterRule, String)>);

impl<'rules> FrontMatter<'rules> {
    /// The front matter of a source, and the text under it.
    pub fn read<'source>(
        source: &'source str,
        rules: &'rules [FrontMatterRule],
    ) -> Result<(Self, &'source str), FrontmatterFault> {
        if source.contains('\r') {
            return Err(FrontmatterFault::UnsupportedSyntax);
        }
        let (header, text) = match source.strip_prefix("---\n") {
            None => ("", source),
            Some(rest) => match rest.strip_prefix("---\n") {
                Some(text) => ("", text),
                None => rest
                    .split_once("\n---\n")
                    .ok_or(FrontmatterFault::Unterminated)?,
            },
        };
        if text.trim().is_empty() {
            return Err(FrontmatterFault::EmptyBody);
        }
        Ok((Self::fields(header, rules)?, text))
    }

    fn fields(header: &str, rules: &'rules [FrontMatterRule]) -> Result<Self, FrontmatterFault> {
        let mut fields: Vec<(&FrontMatterRule, String)> = Vec::new();
        for line in header.lines().filter(|line| !line.trim().is_empty()) {
            if line.starts_with([' ', '\t']) {
                let (rule, value) = fields
                    .last_mut()
                    .ok_or(FrontmatterFault::OrphanContinuation)?;
                if rule.front_matter_lines != FrontMatterLines::Continued {
                    return Err(FrontmatterFault::UnsupportedContinuation);
                }
                *value = format!("{value} {}", line.trim()).trim().to_owned();
                continue;
            }
            let (key, value) = line
                .split_once(':')
                .ok_or(FrontmatterFault::UnsupportedSyntax)?;
            let rule = rules
                .iter()
                .find(|rule| rule.front_matter_key.0 == key)
                .ok_or_else(|| FrontmatterFault::UnsupportedKey(FrontmatterKey(key.into())))?;
            if fields.iter().any(|(written, _)| *written == rule) {
                return Err(FrontmatterFault::DuplicateKey);
            }
            fields.push((rule, value.trim().to_owned()));
        }
        for (rule, value) in &fields {
            let admitted = match &rule.front_matter_value {
                FrontMatterValue::AnyValue => true,
                FrontMatterValue::OneOf(values) => values.contains(value),
                FrontMatterValue::Edition => {
                    scalar(value).is_ok_and(|text| datom::read::<Edition>(&text).is_ok())
                }
            };
            if !admitted {
                // The wire has no fault for a value, so the key is named with it.
                return Err(FrontmatterFault::UnsupportedKey(FrontmatterKey(format!(
                    "{}: {value}",
                    rule.front_matter_key.0
                ))));
            }
        }
        Ok(Self(fields))
    }

    /// What a key holds, as it is written.
    pub fn value(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(rule, _)| rule.front_matter_key.0 == key)
            .map(|(_, value)| value.as_str())
    }

    pub fn description(&self) -> Result<String, DescriptionFault> {
        self.value("description").map_or(Ok(String::new()), scalar)
    }

    /// The modules it depends on: `[ "{ Intent seat 0.1 }", … ]`, or
    /// `[ intent:seat:0.1, … ]`.
    pub fn dependencies(&self, kinds: &Kinds) -> Result<Vec<ModuleReference>, FrontmatterFault> {
        let Some(list) = self.value("dependencies") else {
            return Ok(Vec::new());
        };
        let between = |character: char| character == ',' || character.is_whitespace();
        let mut rest = list
            .strip_prefix('[')
            .and_then(|list| list.strip_suffix(']'))
            .ok_or(FrontmatterFault::DependenciesNotList)?
            .trim_start_matches(between);
        let mut dependencies = Vec::new();
        while !rest.is_empty() {
            let (dependency, after) = match rest.strip_prefix('"') {
                Some(quoted) => quoted
                    .split_once('"')
                    .map(|(datom, after)| (kinds.datom_reference(datom), after))
                    .ok_or(FrontmatterFault::InvalidDependency)?,
                None => {
                    let (selector, after) = rest.split_at(rest.find(between).unwrap_or(rest.len()));
                    (kinds.reference(selector), after)
                }
            };
            dependencies.push(dependency.ok_or(FrontmatterFault::InvalidDependency)?);
            rest = after.trim_start_matches(between);
        }
        Ok(dependencies)
    }
}

/// The text a value writes: plain as it stands, `"…"` with `\"` and `\\` in
/// it, or `'…'` with `''` in it.
fn scalar(value: &str) -> Result<String, DescriptionFault> {
    let Some(quote) = value.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
        return if value.starts_with(['>', '|', '[', '{']) {
            Err(DescriptionFault::BlockOrCollection)
        } else {
            Ok(value.to_owned())
        };
    };
    let mut text = String::new();
    let mut rest = value[1..].chars();
    while let Some(character) = rest.next() {
        if character == '\\' && quote == '"' {
            match rest.next() {
                Some(escaped @ ('"' | '\\')) => text.push(escaped),
                Some(_) => return Err(DescriptionFault::UnsupportedEscape),
                None => return Err(DescriptionFault::UnterminatedEscape),
            }
        } else if character != quote {
            text.push(character);
        } else if rest.as_str().is_empty() {
            return Ok(text);
        } else if quote == '\'' && rest.next() == Some('\'') {
            text.push('\'');
        } else {
            return Err(DescriptionFault::TrailingTokens);
        }
    }
    Err(DescriptionFault::UnterminatedQuote)
}
