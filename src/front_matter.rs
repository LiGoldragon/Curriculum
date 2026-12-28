//! The front matter of a module's source: `key: value` lines between two
//! `---` lines. An indented line goes on with the value above it.

use crate::kinds::Kinds;
use signal_curriculum_nexus::{DescriptionFault, FrontmatterFault, ModuleReference};

/// Each key a source writes, with its value on one line.
pub struct FrontMatter<'source>(Vec<(&'source str, String)>);

/// The module's domain. With no branch, it is universal in that domain.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModuleDomain {
    pub name: String,
    pub branch: Option<String>,
}

/// An authored `roles: All` audience, less the roles in `except`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllRoles {
    pub except: Vec<String>,
}

impl<'source> FrontMatter<'source> {
    /// The front matter a source begins with, and the text under it.
    pub fn read(source: &'source str) -> Result<(Self, &'source str), FrontmatterFault> {
        let (header, text) = source
            .strip_prefix("---")
            .filter(|rest| rest.starts_with('\n'))
            .and_then(|rest| rest.split_once("\n---\n"))
            .ok_or(FrontmatterFault::Unterminated)?;
        if text.trim().is_empty() {
            return Err(FrontmatterFault::EmptyBody);
        }
        let mut fields: Vec<(&str, String)> = Vec::new();
        for line in header.lines().filter(|line| !line.trim().is_empty()) {
            if line.starts_with([' ', '\t']) {
                let (_, value) = fields
                    .last_mut()
                    .ok_or(FrontmatterFault::OrphanContinuation)?;
                *value = format!("{value} {}", line.trim()).trim().to_owned();
                continue;
            }
            let (key, value) = line
                .split_once(':')
                .ok_or(FrontmatterFault::UnsupportedSyntax)?;
            if fields.iter().any(|(written, _)| *written == key) {
                return Err(FrontmatterFault::DuplicateKey);
            }
            fields.push((key, value.trim().to_owned()));
        }
        Ok((Self(fields), text))
    }

    /// What a key holds, as it is written.
    pub fn value(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(written, _)| *written == key)
            .map(|(_, value)| value.as_str())
    }

    /// A branch name belongs to the domain named in the same header.
    pub fn domain(&self) -> Option<ModuleDomain> {
        self.name("domain").map(|name| ModuleDomain {
            name,
            branch: self.name("domain-branch"),
        })
    }

    /// A bare name ends before its front-matter comment.
    fn name(&self, key: &str) -> Option<String> {
        let name = uncommented(self.value(key)?);
        (!name.is_empty()).then(|| name.to_owned())
    }

    pub fn all_roles(&self) -> Result<Option<AllRoles>, FrontmatterFault> {
        if self.value("roles").map(uncommented) != Some("All") {
            return Ok(None);
        }
        let except = match self.value("except").map(uncommented) {
            None => Vec::new(),
            Some(value) => value
                .strip_prefix('[')
                .and_then(|list| list.strip_suffix(']'))
                .ok_or(FrontmatterFault::UnsupportedSyntax)?
                .split(',')
                .map(str::trim)
                .filter(|role| !role.is_empty())
                .map(str::to_owned)
                .collect(),
        };
        Ok(Some(AllRoles { except }))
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

fn uncommented(value: &str) -> &str {
    value
        .match_indices('#')
        .find(|(at, _)| *at == 0 || value[..*at].ends_with(char::is_whitespace))
        .map_or(value, |(at, _)| value[..at].trim_end())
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
