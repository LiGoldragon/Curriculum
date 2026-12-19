//! Context rendering as the startup bundle depends on it: the target's
//! conditions, literals and placeholders.
use signal_curriculum_nexus::{Target, TemplateFault};

#[test]
fn target_rendering_precedes_hashing_and_preserves_raw_and_shell_literals() {
    use curriculum::context_render;
    let text = "{% if claude %}\nCLAUDE\n{% else %}\nOTHER\n{% endif %}\n{% raw %}\n{{literal}}\n{% endraw %}\n${VAR:?}\n";
    assert_eq!(
        context_render::render(&Target::Claude, text).unwrap(),
        "CLAUDE\n{{literal}}\n${VAR:?}\n"
    );
    assert_eq!(
        context_render::render(&Target::Codex, text).unwrap(),
        "OTHER\n{{literal}}\n${VAR:?}\n"
    );
    for bad in [
        "{% endif %}",
        "{% if unknown %}",
        "{% if claude %}\nmissing end",
        "{{unknown}}",
    ] {
        assert!(context_render::render(&Target::Claude, bad).is_err());
    }
}

#[test]
fn context_variables_require_a_complete_identifier_placeholder() {
    use curriculum::context_render;
    let literal = concat!(
        "```json\n",
        "{\"type\":\"assistant\",\"message\":{\"usage\":{\"input_tokens\":2}}}\n",
        "```\n",
        "}} {{ {{ }} {{123}} {{not a name}} {{\"key\":1}}\n",
        "Unicode: café; shell: ${VAR:?}; unclosed: {{name\n",
    );
    for target in [Target::Claude, Target::Codex, Target::Pi, Target::OpenCode] {
        assert_eq!(context_render::render(&target, literal).unwrap(), literal);
        for variable in [
            "{{unknown}}",
            "{{ unknown_2 }}",
            "{{_name}}",
            "literal }} then {{ missing }}",
        ] {
            assert_eq!(
                context_render::render(&target, variable).unwrap_err(),
                TemplateFault::UnresolvedVariable
            );
        }
        assert_eq!(
            context_render::render(&target, "{% raw %}\n{{unknown}}\n{% endraw %}\n").unwrap(),
            "{{unknown}}\n"
        );
    }
    assert_eq!(
        context_render::render(
            &Target::Codex,
            "{% if claude %}\n{{unknown}}\n{% endif %}\n"
        )
        .unwrap(),
        ""
    );
}
