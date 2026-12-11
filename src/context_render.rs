//! Existing target/raw syntax, now strict about malformed and unknown directives.
use crate::{
    registry::{FaultsHeldModule, SkillEntry},
    startup_metadata::sha256,
};
use signal_curriculum_nexus::{
    ContextProvenance, ContextRendering, IntegrityFailure, MarkdownSegment, ModuleFault,
    RenderedDescription, RenderedSha256, ResolvedModule, SegmentByteLength, SegmentSha256,
    StartupPlacement, Target, TemplateFault,
    markdown::{AuthoredModuleName, ModuleBody, Nested, SEGMENT_SEPARATOR, prelude},
};

/// Target rendering precedes presentation. The standalone role description
/// and the kept interior hash retain their previous text.
pub(crate) struct RenderedModule {
    description: Option<RenderedDescription>,
    body: String,
}

impl RenderedModule {
    /// The module's text rendered for the target; a fault is the held module's.
    pub(crate) fn from_entry(
        target: &Target,
        entry: &SkillEntry,
    ) -> Result<Self, IntegrityFailure> {
        Self::from_source(target, &entry.body).map_err(|fault| fault.in_module(&entry.identity))
    }

    fn from_source(target: &Target, source: &str) -> Result<Self, ModuleFault> {
        let body = render(
            target,
            crate::startup_metadata::instructions(source).map_err(ModuleFault::Frontmatter)?,
        )
        .map_err(ModuleFault::Template)?;
        let description = render(target, &crate::startup_metadata::description(source)?)
            .map_err(ModuleFault::Template)?;
        Ok(Self {
            body,
            description: (!description.trim().is_empty())
                .then_some(RenderedDescription(description)),
        })
    }

    pub(crate) fn interior(&self) -> String {
        match &self.description {
            Some(description) => format!("{}\n\n{}", description.0, self.body),
            None => self.body.clone(),
        }
    }

    pub(crate) fn provenance(
        &self,
        source: ResolvedModule,
        placement: StartupPlacement,
        ordinal: i64,
        rendering: ContextRendering,
    ) -> ContextProvenance {
        ContextProvenance {
            module_identity: source.module_identity,
            repository_name: source.repository_name,
            source_revision: source.source_revision,
            source_relative_path: source.source_relative_path,
            source_sha256: source.source_sha256,
            body_sha256: source.body_sha256,
            rendered_sha256: RenderedSha256(sha256(self.interior().as_bytes())),
            startup_placement: placement,
            integer: ordinal,
            context_rendering: rendering,
        }
    }
}

struct Segment {
    identity: String,
    text: String,
}

/// The ordered pieces of one startup placement or the context of one role.
#[derive(Default)]
pub(crate) struct ModuleContext {
    segments: Vec<Segment>,
}

impl ModuleContext {
    /// Appends one module's segment. Its ID in the prelude is the registry's
    /// declared name, the one name selectors resolve and mappings key on;
    /// the source basename decides only the title and is checked against it.
    pub(crate) fn push(
        &mut self,
        declared_name: &str,
        module: &ResolvedModule,
        rendered: &RenderedModule,
    ) -> Result<ContextRendering, IntegrityFailure> {
        let held = |fault: ModuleFault| fault.in_module(&module.module_identity);
        let name =
            AuthoredModuleName::from_source(&module.module_identity, &module.source_relative_path)
                .ok_or_else(|| {
                    held(ModuleFault::NameMismatch(
                        module.source_relative_path.clone(),
                    ))
                })?;
        let identity = declared_name.to_owned();
        let description = rendered.description.clone();
        let mut text = name
            .opening(description.as_ref())
            .ok_or_else(|| held(ModuleFault::InvalidMarkdownDescription))?;
        text.push_str(&ModuleBody(&rendered.body).nested());
        let evidence = MarkdownSegment {
            rendered_description_option: description,
            segment_byte_length: SegmentByteLength(
                i64::try_from(text.len()).map_err(|_| held(ModuleFault::SegmentTooLarge))?,
            ),
            segment_sha256: SegmentSha256(sha256(text.as_bytes())),
        };
        self.segments.push(Segment { identity, text });
        Ok(ContextRendering::Markdown(evidence))
    }

    pub(crate) fn len(&self) -> i64 {
        self.segments.len() as i64
    }

    /// The first startup part owns the full prelude; each part owns the
    /// separator immediately before its Markdown segment.
    pub(crate) fn startup_parts(self) -> Vec<String> {
        if self.segments.is_empty() {
            return Vec::new();
        }
        let ids: Vec<_> = self
            .segments
            .iter()
            .map(|segment| segment.identity.clone())
            .collect();
        let mut opening = prelude(&ids);
        self.segments
            .into_iter()
            .map(|segment| {
                let mut part = std::mem::take(&mut opening);
                part.push_str(SEGMENT_SEPARATOR);
                part.push_str(&segment.text);
                part
            })
            .collect()
    }

    pub(crate) fn startup_text(self) -> String {
        self.startup_parts().concat()
    }

    pub(crate) fn role_text(self) -> String {
        if self.segments.is_empty() {
            format!("{}\n", prelude(&[]))
        } else {
            self.startup_text()
        }
    }
}

pub fn render(target: &Target, body: &str) -> Result<String, TemplateFault> {
    let mut output = String::new();
    let mut conditions = Vec::<(bool, bool)>::new();
    let mut raw = false;
    for line in body.split_inclusive('\n') {
        let directive = line.trim();
        if raw {
            if directive == "{% endraw %}" {
                raw = false;
            } else if conditions.iter().all(|(selected, _)| *selected) {
                output.push_str(line);
            }
            continue;
        }
        let selected = match directive {
            "{% if claude %}" => Some(matches!(target, Target::Claude)),
            "{% if codex %}" => Some(matches!(target, Target::Codex)),
            "{% if pi %}" => Some(matches!(target, Target::Pi)),
            "{% if opencode %}" => Some(matches!(target, Target::OpenCode)),
            "{% raw %}" => {
                raw = true;
                continue;
            }
            "{% else %}" => {
                let Some((selected, seen)) = conditions.last_mut() else {
                    return Err(TemplateFault::ElseWithoutCondition);
                };
                if *seen {
                    return Err(TemplateFault::DuplicateElse);
                }
                *selected = !*selected;
                *seen = true;
                continue;
            }
            "{% endif %}" => {
                if conditions.pop().is_none() {
                    return Err(TemplateFault::EndifWithoutCondition);
                }
                continue;
            }
            _ => None,
        };
        if let Some(selected) = selected {
            conditions.push((selected, false));
            continue;
        }
        if directive.starts_with("{%") || directive == "{% endraw %}" {
            return Err(TemplateFault::UnsupportedDirective);
        }
        if conditions.iter().all(|(selected, _)| *selected) {
            if line.split("{{").skip(1).any(|candidate| {
                let Some((name, _)) = candidate.split_once("}}") else {
                    return false;
                };
                let mut name = name.trim().bytes();
                name.next()
                    .is_some_and(|first| first.is_ascii_alphabetic() || first == b'_')
                    && name.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            }) {
                return Err(TemplateFault::UnresolvedVariable);
            }
            output.push_str(line);
        }
    }
    if raw || !conditions.is_empty() {
        return Err(TemplateFault::Unterminated);
    }
    Ok(output)
}
