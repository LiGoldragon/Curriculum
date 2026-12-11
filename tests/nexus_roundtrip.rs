mod support;
use curriculum::registry::IdentityText;
use datom_codec::{Actualizing, Budget, Potential};
use protos::ReaderBudget;
use sha2::{Digest, Sha256};
use signal_curriculum_nexus::{
    IntegrityFailure, ModuleFault, ModuleSelector, Output, Refusal, RequestFault, TemplateFault,
};
use std::{
    fs,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
/// The refusal the curriculum CLI wrote to stderr: it prints a refusal as its datom text.
fn presented_refusal(stderr: &[u8]) -> Refusal {
    Potential::<Refusal>::from(String::from_utf8(stderr.to_vec()).unwrap().trim())
        .actualize(&mut Budget {
            remaining: 1_048_576,
            reader: ReaderBudget::try_from(1_048_576).unwrap(),
            depth: 0,
            maximum_depth: 1024,
        })
        .unwrap()
}
/// The fault of the held module that a refusal names.
fn module_fault(refusal: Refusal) -> ModuleFault {
    let Refusal::SourceIntegrity(IntegrityFailure::HeldModule(held)) = refusal else {
        panic!("expected the fault of a held module, found {refusal:?}");
    };
    held.module_fault
}
fn invoke(runtime: &std::path::Path, text: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_curriculum"))
        .env("XDG_RUNTIME_DIR", runtime)
        .arg(text)
        .output()
        .unwrap()
}
#[test]
fn native_nexus_composes_by_ids_and_refuses_retired_paths_and_inline_prose() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    let runtime = base.join("runtime");
    fs::create_dir(&runtime).unwrap();
    let records = base.join("flows");
    fs::create_dir(&records).unwrap();
    // The Nexus binds inside an already provisioned runtime directory.
    fs::create_dir(runtime.join("curriculum")).unwrap();
    let stdout_path = base.join("nexus.stdout");
    let stderr_path = base.join("nexus.stderr");
    let roots = [
        base.join("psyche-belief"),
        base.join("mind-belief"),
        base.join("field-belief"),
    ];
    for (index, root) in roots.iter().enumerate() {
        fs::create_dir(root).unwrap();
        fs::create_dir_all(root.join(".git")).unwrap();
        let revision = ["a", "b", "c"][index].repeat(40);
        write_source(root.join(".git/HEAD"), format!("{revision}\n")).unwrap();
    }
    fs::create_dir(roots[1].join("role")).unwrap();
    fs::create_dir(roots[1].join("notion")).unwrap();
    write_source(
        roots[1].join("notion/role-witness/0.md"),
        "NOTION_WIRE_BODY",
    )
    .unwrap();
    write_source(
        roots[1].join("role/book-description/0.md"),
        "Publish a current book.",
    )
    .unwrap();
    let refresh_program = base.join("refresh-contexts");
    write_source(&refresh_program, "#!/bin/sh\nexit 0\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&refresh_program, fs::Permissions::from_mode(0o700)).unwrap();
    for kind in ["spirit", "intent"] {
        fs::create_dir(roots[0].join(kind)).unwrap();
    }
    fs::create_dir(roots[2].join("compensation")).unwrap();
    write_source(roots[0].join("spirit/core/0.md"), "SPIRIT_BODY").unwrap();
    write_source(roots[0].join("intent/seat/0.md"), "INTENT_BODY").unwrap();
    write_source(
        roots[0].join("rationale/representation/0.md"),
        "---\nmodule: rationale:representation:0\n---\n\nRATIONALE_SOURCE_BODY\n",
    )
    .unwrap();
    write_source(
        roots[2].join("compensation/illustration/0.md"),
        "---\ndescription: instruction\ndependencies: [rationale:representation:0]\nplacement: user\n---\nEXACT_USER_BODY\n{\"message\":{\"usage\":{\"input_tokens\":2}}}\n",
    )
    .unwrap();
    let state_modules = [
        ("astra-staffing", "EXACT_ASTRA_STAFFING_STATE"),
        ("hosts", "EXACT_HOSTS_STATE"),
        ("openai-abundance", "EXACT_OPENAI_ABUNDANCE_STATE"),
        ("timeline", "EXACT_TIMELINE_STATE"),
    ];
    for (subject, body) in state_modules {
        write_source(roots[2].join(format!("state/{subject}/0.md")), body).unwrap();
    }
    let roles = base.join("roles.datom");
    write_source(
        &roles,
        "Roles.{ [ { book ClaudeAgent sonnet Medium Unrestricted { Role book-description Single.0 } [ { Spirit core Single.0 } { Intent seat Single.0 } { Compensation illustration Single.0 } { Notion role-witness Single.0 } ] Explicit.[ Read Bash Agent Artifact ArtifactComments ] Only.[ { Operation Book } ] } { statebook ClaudeAgent sonnet Medium Unrestricted { Role book-description Single.0 } [ { Spirit core Single.0 } { Intent seat Single.0 } { State hosts Single.0 } ] Explicit.[ Read ] Any } ] }",
    )
    .unwrap();
    for root in &roots {
        support::declare(root);
    }
    write_source(
        roots[0].join("vision/wire/0.3.1.md"),
        "Earlier wire fixture.\n",
    )
    .unwrap();
    let wire_selected = "Selected wire fixture.\n";
    write_source(roots[0].join("vision/wire/0.3.2.md"), wire_selected).unwrap();
    let declarations = roots[0].join("modules.datom");
    let original = fs::read_to_string(&declarations).unwrap();
    fs::write(
        declarations,
        format!(
            "{} {{ {{ Vision wire Number.{{ 0 3 1 }} }} «vision/wire/0.3.1.md» }} \
             {{ {{ Vision wire Number.{{ 0 3 2 }} }} «vision/wire/0.3.2.md» }} ]",
            original.trim_end().strip_suffix(']').unwrap(),
        ),
    )
    .unwrap();
    let current_psyche_revision = "a".repeat(40);
    let child = Command::new(env!("CARGO_BIN_EXE_curriculum-nexus"))
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("CURRICULUM_CONTEXT_LAYOUT", "2")
        .env("CURRICULUM_CONTEXT_REFRESH_PROGRAM", &refresh_program)
        .env("CURRICULUM_ROLES_FILE", &roles)
        .env("CURRICULUM_PSYCHES_REPOSITORY_DIR", &roots[0])
        .env("CURRICULUM_MIND_CONTEXT_DIR", &roots[1])
        .env("CURRICULUM_FIELD_CONTEXT_DIR", &roots[2])
        .env("CURRICULUM_RECORDS_DIR", &records)
        .stdout(Stdio::from(fs::File::create(&stdout_path).unwrap()))
        .stderr(Stdio::from(fs::File::create(&stderr_path).unwrap()))
        .spawn()
        .unwrap();
    let socket = runtime.join("curriculum/curriculum.sock");
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut running = Running(child);
    while !socket.exists() {
        let status = running.0.try_wait().expect("read Nexus child status");
        if status.is_some() || Instant::now() >= deadline {
            let timed_out = status.is_none();
            let terminal = if let Some(status) = status {
                status
            } else {
                running.0.kill().expect("stop timed-out Nexus child");
                running.0.wait().expect("reap timed-out Nexus child")
            };
            panic!(
                "Nexus failed before socket {}; timed_out={timed_out}; status={terminal}; stdout:\n{}\nstderr:\n{}",
                socket.display(),
                fs::read_to_string(&stdout_path).expect("read Nexus stdout"),
                fs::read_to_string(&stderr_path).expect("read Nexus stderr")
            );
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let response = invoke(
        &runtime,
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } ] [ { Compensation illustration Single.0 } ] [] }",
    );
    assert!(
        response.status.success(),
        "{}",
        String::from_utf8_lossy(&response.stderr)
    );
    let text = String::from_utf8(response.stdout).unwrap();
    assert!(text.starts_with("StartupComposed."));
    assert!(text.contains("EXACT_USER_BODY"));
    assert!(text.contains(r#"{"message":{"usage":{"input_tokens":2}}}"#));
    assert!(text.contains("field-belief"));
    assert!(!text.contains("Rationale"));
    assert!(!text.contains("rationale:representation:0"));
    assert!(!text.contains("RATIONALE_SOURCE_BODY"));

    let rationale = invoke(
        &runtime,
        "ResolveSources.[ { Rationale representation Single.0 } ]",
    );
    assert!(rationale.status.success(), "{:?}", rationale.stderr);
    let rationale_text = String::from_utf8(rationale.stdout).unwrap();
    assert!(rationale_text.starts_with("SourcesResolved."));
    assert!(rationale_text.contains("rationale/representation/0.md"));
    assert!(rationale_text.contains("RATIONALE_SOURCE_BODY"));
    for request in [
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } { Rationale representation Single.0 } ] [] [] }",
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } ] [ { Rationale representation Single.0 } ] [] }",
    ] {
        let refusal = invoke(&runtime, request);
        assert!(!refusal.status.success());
        assert_eq!(
            presented_refusal(&refusal.stderr),
            Refusal::InvalidRequest(RequestFault::WrongPlacement(ModuleSelector(
                "rationale:representation:0".into()
            )))
        );
    }
    let ordinary = invoke(
        &runtime,
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } ] [] [] }",
    );
    assert!(ordinary.status.success(), "{:?}", ordinary.stderr);
    let ordinary_text = String::from_utf8(ordinary.stdout).unwrap();
    assert!(ordinary_text.starts_with("StartupComposed."));
    assert!(!ordinary_text.contains("Rationale"));
    assert!(!ordinary_text.contains("RATIONALE_SOURCE_BODY"));

    for (_, body) in state_modules {
        assert!(!text.contains(body), "State entered startup composition");
    }
    let state_user = invoke(
        &runtime,
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } ] [ { State hosts Single.0 } ] [] }",
    );
    assert!(state_user.status.success());
    let state_user_text = String::from_utf8(state_user.stdout).unwrap();
    assert!(state_user_text.contains("EXACT_HOSTS_STATE"));
    assert!(state_user_text.contains("field-belief"));
    assert!(state_user_text.contains("state/hosts/0.md"));
    let state_system = invoke(
        &runtime,
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } { State hosts Single.0 } ] [] [] }",
    );
    assert!(!state_system.status.success());
    assert_eq!(
        presented_refusal(&state_system.stderr),
        Refusal::InvalidRequest(RequestFault::WrongPlacement(ModuleSelector(
            "state:hosts:0".into()
        )))
    );
    let modules = invoke(&runtime, "ModulesVerbose");
    assert!(modules.status.success());
    let module_text = String::from_utf8_lossy(&modules.stdout);
    assert!(module_text.starts_with("ModulesVerbose."));
    assert_eq!(module_text.matches("State").count(), state_modules.len());
    for (subject, _) in state_modules {
        assert!(module_text.contains(subject));
    }
    for (subject, body) in state_modules {
        let state = invoke(
            &runtime,
            &format!("ResolveSources.[ {{ State {subject} Single.0 }} ]"),
        );
        assert!(state.status.success());
        assert!(String::from_utf8_lossy(&state.stdout).contains(body));
    }
    assert!(
        !invoke(&runtime, "ResolveSources.[ { State absent Single.0 } ]")
            .status
            .success()
    );
    let sources = invoke(
        &runtime,
        "ResolveSources.[ { Compensation illustration Single.0 } ]",
    );
    assert!(sources.status.success());
    let source_text = String::from_utf8_lossy(&sources.stdout);
    assert!(source_text.contains("compensation/illustration/0.md"));
    assert!(source_text.contains("rationale/representation/0.md"));
    let psyche_sources = invoke(&runtime, "ResolveSources.[ { Intent seat Single.0 } ]");
    assert!(psyche_sources.status.success());
    assert!(String::from_utf8_lossy(&psyche_sources.stdout).contains(&current_psyche_revision));
    let prefix = invoke(&runtime, "ResolveSources.[ { Vision wire Pair.{ 0 3 } } ]");
    assert!(prefix.status.success());
    let reply = Potential::<Output>::from(String::from_utf8(prefix.stdout).unwrap())
        .actualize(&mut Budget {
            remaining: 1_048_576,
            reader: ReaderBudget::try_from(1_048_576).unwrap(),
            depth: 0,
            maximum_depth: 1024,
        })
        .unwrap();
    let Output::SourcesResolved(rows) = reply else {
        panic!("expected a typed sources reply");
    };
    let [row] = rows.as_slice() else {
        panic!("expected exactly one resolved source");
    };
    assert_eq!(
        row.module_identity.identity_text().unwrap(),
        "vision:wire:0.3.2"
    );
    assert_eq!(row.source_revision.0, current_psyche_revision);
    assert_eq!(row.source_relative_path.0, "vision/wire/0.3.2.md");
    assert_eq!(
        row.source_sha256.0,
        format!("{:x}", Sha256::digest(wire_selected))
    );
    let role = invoke(&runtime, "ComposeRole.{ book ClaudeAgent }");
    assert!(role.status.success());
    let role_text = String::from_utf8_lossy(&role.stdout);
    assert!(role_text.contains("Only."));
    assert!(role_text.contains("EXACT_USER_BODY"));
    for (_, body) in state_modules {
        assert!(!role_text.contains(body), "State entered role composition");
    }
    let state_role = invoke(&runtime, "ComposeRole.{ statebook ClaudeAgent }");
    assert!(state_role.status.success());
    assert!(String::from_utf8_lossy(&state_role.stdout).contains("EXACT_HOSTS_STATE"));
    assert!(
        String::from_utf8_lossy(&role.stdout)
            .contains(r#"{"message":{"usage":{"input_tokens":2}}}"#)
    );
    let stage = base.join("role-projection");
    let packet_path = ".claude/agents/book.md";
    let project = |destinations: &str| {
        Command::new(env!("CARGO_BIN_EXE_curriculum-project"))
            .arg(format!(
                "ProjectRoles.{{ {} {} [ {destinations} ] }}",
                socket.display(),
                stage.display()
            ))
            .output()
            .unwrap()
    };
    let book = format!("{{ {{ book ClaudeAgent }} {packet_path} }}");
    let projected = project(&book);
    assert!(
        projected.status.success(),
        "{}",
        String::from_utf8_lossy(&projected.stdout)
    );
    assert_eq!(projected.stdout, b"RolesProjected.1\n");
    let inventory_path = "skills/generated-role-outputs.datom";
    let provenance_path = "skills/generated-role-provenance.datom";
    let packet = fs::read_to_string(stage.join(packet_path)).unwrap();
    let inventory = fs::read_to_string(stage.join(inventory_path)).unwrap();
    let provenance = fs::read_to_string(stage.join(provenance_path)).unwrap();
    assert!(packet.contains("NOTION_WIRE_BODY"));
    assert!(inventory.contains(packet_path));
    assert!(provenance.contains("notion:role-witness:0"));
    assert!(provenance.contains(&"b".repeat(40)));

    for old in [
        "ResolveSources.[ { Vision wire Span.{ 0 1 } } ]",
        "ResolveSkills.[ { Vision wire All } ]",
        "RebuildSkills",
        "CheckSkills",
        "EditSkills.{ [] [] [] }",
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } ] [ «/tmp/arbitrary.md» ] [] }",
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } ] [ «inline prompt text» ] [] }",
    ] {
        assert!(!invoke(&runtime, old).status.success(), "accepted {old}");
    }
    assert!(!base.join("tools").exists());
    assert!(!base.join(".claude").exists());
    write_source(
        roots[2].join("compensation/illustration/0.md"),
        "CHANGED_SOURCE",
    )
    .unwrap();
    let changed = invoke(
        &runtime,
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } ] [ { Compensation illustration Single.0 } ] [] }",
    );
    assert!(
        changed.status.success(),
        "{}",
        String::from_utf8_lossy(&changed.stderr)
    );
    let changed_text = String::from_utf8(changed.stdout).unwrap();
    assert!(changed_text.starts_with("StartupComposed."));
    assert!(changed_text.contains("CHANGED_SOURCE"));
    assert!(!changed_text.contains("EXACT_USER_BODY"));
    let changed_role = invoke(&runtime, "ComposeRole.{ book ClaudeAgent }");
    assert!(changed_role.status.success());
    let changed_role_text = String::from_utf8(changed_role.stdout).unwrap();
    assert!(changed_role_text.contains("CHANGED_SOURCE"));
    assert!(!changed_role_text.contains("EXACT_USER_BODY"));
    let refused_batch = project(&format!(
        "{book} {{ {{ missing ClaudeAgent }} .claude/agents/missing.md }}"
    ));
    assert!(!refused_batch.status.success());
    assert!(String::from_utf8_lossy(&refused_batch.stdout).starts_with("ProjectionRejected."));
    assert_eq!(fs::read_to_string(stage.join(packet_path)).unwrap(), packet);
    assert_eq!(
        fs::read_to_string(stage.join(inventory_path)).unwrap(),
        inventory
    );
    assert_eq!(
        fs::read_to_string(stage.join(provenance_path)).unwrap(),
        provenance
    );
    assert!(!stage.join(".claude/agents/missing.md").exists());
    assert!(project(&book).status.success());
    assert!(
        fs::read_to_string(stage.join(packet_path))
            .unwrap()
            .contains("CHANGED_SOURCE")
    );
    write_source(
        roots[2].join("compensation/illustration/0.md"),
        "{{ missing_variable }}",
    )
    .unwrap();
    for request in [
        "ComposeStartup.{ { Operation Book } Claude [ { Spirit core Single.0 } { Intent seat Single.0 } ] [ { Compensation illustration Single.0 } ] [] }",
        "ComposeRole.{ book ClaudeAgent }",
    ] {
        let refused = invoke(&runtime, request);
        assert!(!refused.status.success());
        assert_eq!(
            module_fault(presented_refusal(&refused.stderr)),
            ModuleFault::Template(TemplateFault::UnresolvedVariable)
        );
        // The default CLI presents a refusal on stderr. Read the wire itself
        // to assert its typed shape independently of that presentation.
        use datom_codec::{Actualizing, Budget, Potential};
        use protos::ReaderBudget;
        let input = Potential::<signal_curriculum_nexus::Input>::from(request)
            .actualize(&mut Budget {
                remaining: 1_048_576,
                reader: ReaderBudget::try_from(1_048_576).unwrap(),
                depth: 0,
                maximum_depth: 1024,
            })
            .unwrap();
        let output = signal_reply(&socket, &input);
        let Output::Rejected(refusal) = output else {
            panic!("expected a refusal, found {output:?}");
        };
        assert_eq!(
            module_fault(refusal),
            ModuleFault::Template(TemplateFault::UnresolvedVariable)
        );
    }
}

fn write_source(
    path: impl AsRef<std::path::Path>,
    contents: impl AsRef<[u8]>,
) -> std::io::Result<()> {
    let path = path.as_ref();
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(path, contents)
}

fn signal_reply(
    socket: &std::path::Path,
    input: &signal_curriculum_nexus::Input,
) -> signal_curriculum_nexus::Output {
    use std::io::{Read, Write};
    let mut stream = std::os::unix::net::UnixStream::connect(socket).unwrap();
    let request = rkyv::to_bytes::<rkyv::rancor::Error>(input).unwrap();
    stream
        .write_all(&u32::try_from(request.len()).unwrap().to_be_bytes())
        .unwrap();
    stream.write_all(&request).unwrap();
    let mut length = [0; 4];
    stream.read_exact(&mut length).unwrap();
    let mut reply = vec![0; u32::from_be_bytes(length) as usize];
    stream.read_exact(&mut reply).unwrap();
    rkyv::from_bytes::<signal_curriculum_nexus::Output, rkyv::rancor::Error>(&reply).unwrap()
}
