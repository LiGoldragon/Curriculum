mod support;
#[cfg(feature = "datom")]
use curriculum::registry::ModuleReferenceConversion;
use curriculum::registry::{IdentityText, ModuleIdentityConversion, valid_id};
use signal_curriculum_nexus::{Number, Revision, Subversion, Version};

#[test]
fn legacy_and_explicit_zero_suffix_are_one_concrete_number() {
    let explicit = "vision:flow-nexus:2.3.5"
        .module_identity(&support::kinds())
        .unwrap();
    assert_eq!(
        explicit.number,
        Number {
            version: Version(2),
            subversion: Subversion(3),
            revision: Revision(5),
        }
    );
    let legacy = "vision:flow-nexus:2"
        .module_identity(&support::kinds())
        .unwrap();
    assert_eq!(
        legacy.number,
        Number {
            version: Version(2),
            subversion: Subversion(0),
            revision: Revision(0)
        }
    );
    for id in [
        "vision:flow-nexus:2.0.0",
        "vision:flow-nexus:0.3.1",
        "vision:flow-nexus:2.3.5",
        "vision:flow-nexus:9223372036854775807.9223372036854775807.9223372036854775807",
    ] {
        assert_eq!(
            id.module_identity(&support::kinds())
                .unwrap()
                .identity_text()
                .unwrap(),
            id
        );
    }
    assert_eq!(
        legacy,
        "vision:flow-nexus:2.0.0"
            .module_identity(&support::kinds())
            .unwrap()
    );
    assert_eq!(legacy.identity_text().unwrap(), "vision:flow-nexus:2.0.0");
}

#[test]
fn text_reader_rejects_malformed_triples_and_does_not_invent_ranges_or_all() {
    for number in [
        "all",
        "2.3",
        "2.3.5.7",
        ".3.5",
        "2..5",
        "2.3.",
        "02.3.5",
        "2.03.5",
        "2.3.05",
        "-2.3.5",
        "2.-3.5",
        "2.3.-5",
        "+2.3.5",
        "2.3. 5",
        "2.3.5 ",
        "2.3.５",
        "9223372036854775808.3.5",
        "2.9223372036854775808.5",
        "2.3.9223372036854775808",
        "2.0.0-3.0.0",
        "2-3.0.0",
        "2-5",
        "2.3.5:7",
    ] {
        let id = format!("vision:flow-nexus:{number}");
        assert!(!valid_id(&id, &support::kinds()), "{id}");
        assert!(id.module_identity(&support::kinds()).is_none(), "{id}");
    }
}

#[cfg(feature = "datom")]
mod declarations_and_startup {
    use super::*;
    use curriculum::registry::{ExpandsSkills, SkillRegistry};
    use datom_codec::{Actualizing, Budget, Potential};
    use protos::ReaderBudget;
    use sha2::{Digest, Sha256};
    use signal_curriculum_nexus::{
        CallerFaculty, DeclaredSelector, FacultyDomain, FacultyRole, MatchedStartupComposition,
        MatchedStartupSelection, MisnamedFile_Data, ModuleFile, ModuleSelector, ReferenceVersion,
        Refusal, RequestFault, RoleName, RoleSelection, SourceFailure, SourceFault,
        StartupPlacement, StartupSelection, Surface, Target,
    };
    use std::{fs, path::PathBuf};

    struct Sources {
        directory: tempfile::TempDir,
        roots: [PathBuf; 3],
    }

    impl Sources {
        fn empty() -> Self {
            let directory = tempfile::tempdir().unwrap();
            let roots = ["psyche", "mind", "field"].map(|name| directory.path().join(name));
            for root in &roots {
                fs::create_dir(root).unwrap();
                fs::write(root.join("modules.datom"), "[]\n").unwrap();
            }
            Self { directory, roots }
        }

        fn write(&self, source: usize, path: &str, text: &str) {
            let path = self.roots[source].join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn read(&self) -> Result<SkillRegistry, SourceFailure> {
            SkillRegistry::from_context_repositories(
                &self.roots,
                &["a", "b", "c"].map(|hex| hex.repeat(40)),
                &support::kind_configuration(),
            )
            .map(|registry| registry.with_front_matter(crate::support::front_matter()))
        }
    }

    #[test]
    fn legacy_and_zero_suffix_number_collide_at_admission_in_both_orders() {
        let legacy = (
            "[ { { Vision flow-nexus Single.2 } «vision/flow-nexus/2.md» } ]",
            "vision/flow-nexus/2.md",
        );
        let explicit = (
            "[ { { Vision flow-nexus Number.{ 2 0 0 } } «vision/flow-nexus/2.0.0.md» } ]",
            "vision/flow-nexus/2.0.0.md",
        );
        for (declarations, duplicate) in [
            ([legacy, explicit], "vision:flow-nexus:2.0.0"),
            ([explicit, legacy], "vision:flow-nexus:2"),
        ] {
            let sources = Sources::empty();
            for (root, (declaration, path)) in declarations.into_iter().enumerate() {
                sources.write(root, path, "Body.\n");
                sources.write(root, "modules.datom", declaration);
            }
            assert_eq!(
                sources.read().unwrap_err(),
                SourceFailure::DuplicateModule(
                    duplicate.module_identity(&support::kinds()).unwrap()
                )
            );
        }
    }

    #[test]
    fn declaration_checks_exact_filename_and_rejects_malformed_typed_components() {
        let negative = |version, subversion, revision| {
            SourceFault::NegativeVersion(ReferenceVersion::Exact(Number {
                version: Version(version),
                subversion: Subversion(subversion),
                revision: Revision(revision),
            }))
        };
        let misnamed = |selector: &str, file: &str| {
            SourceFault::MisnamedFile(MisnamedFile_Data {
                module_selector: ModuleSelector(selector.into()),
                module_file: ModuleFile(file.into()),
            })
        };
        for (version, filename, expected) in [
            (
                "Number.{ 2 3 5 }",
                "2.md",
                misnamed("vision:flow-nexus:2.3.5", "vision/flow-nexus/2.md"),
            ),
            (
                "Single.2",
                "2.1.0.md",
                misnamed("vision:flow-nexus:2", "vision/flow-nexus/2.1.0.md"),
            ),
            (
                "Single.2",
                "2.0.1.md",
                misnamed("vision:flow-nexus:2", "vision/flow-nexus/2.0.1.md"),
            ),
            (
                "Number.{ 2 0 0 }",
                "2.md",
                misnamed("vision:flow-nexus:2.0.0", "vision/flow-nexus/2.md"),
            ),
            ("Number.{ -2 3 5 }", "-2.3.5.md", negative(-2, 3, 5)),
            ("Number.{ 2 -3 5 }", "2.-3.5.md", negative(2, -3, 5)),
            ("Number.{ 2 3 -5 }", "2.3.-5.md", negative(2, 3, -5)),
        ] {
            let sources = Sources::empty();
            let path = format!("vision/flow-nexus/{filename}");
            sources.write(0, &path, "Body.\n");
            sources.write(
                0,
                "modules.datom",
                &format!("[ {{ {{ Vision flow-nexus {version} }} «{path}» }} ]"),
            );
            // A misnamed file refuses its module; a negative version, which
            // cannot be spelled as a name, still refuses the registry.
            let read = sources.read();
            let failure = if matches!(expected, SourceFault::MisnamedFile(_)) {
                crate::support::refused(read)
            } else {
                read.unwrap_err()
            };
            let SourceFailure::InvalidSource(failure) = failure else {
                panic!("expected an invalid source");
            };
            assert!(
                std::path::Path::new(&failure.source_path.0).ends_with("psyche/modules.datom"),
                "{}",
                failure.source_path.0
            );
            assert_eq!(failure.source_fault, expected, "{version} {filename}");
        }
    }

    #[test]
    fn legacy_and_dotted_state_remain_discoverable_without_entering_system() {
        let sources = fixture();
        sources.write(2, "state/hosts/0.md", "LEGACY_STATE_BODY\n");
        sources.write(2, "state/hosts/2.3.5.md", "TRIPLE_STATE_BODY\n");
        sources.write(
            2,
            "modules.datom",
            "[ { { State hosts Single.0 } «state/hosts/0.md» }
               { { State hosts Number.{ 2 3 5 } } «state/hosts/2.3.5.md» } ]",
        );
        let registry = sources.read().unwrap();
        let records = sources.directory.path().join("records");
        fs::create_dir(&records).unwrap();
        let mut selection = startup_selection(
            "{ { Code Curriculum } Codex
               [ { Spirit core Single.0 } { Intent seat Single.0 } ] [] [] }",
        );
        let baseline = curriculum::startup::compose(&registry, &records, &selection).unwrap();
        for (id, path, body) in [
            ("state:hosts:0", "state/hosts/0.md", "LEGACY_STATE_BODY"),
            (
                "state:hosts:2.3.5",
                "state/hosts/2.3.5.md",
                "TRIPLE_STATE_BODY",
            ),
        ] {
            let identity = id.module_identity(&support::kinds()).unwrap();
            assert!(
                registry
                    .listed_modules_verbose()
                    .unwrap()
                    .iter()
                    .any(|row| row.module.module_identity == identity)
            );
            let resolved = registry.resolved_sources(&[id.into()]).unwrap();
            let [found] = resolved.as_slice() else {
                panic!("State must resolve exactly: {id}");
            };
            assert_eq!(found.module_identity, identity);
            assert_eq!(found.source_relative_path.0, path);
            assert!(found.string.contains(body));
            assert!(!baseline.system_text.0.contains(id));
            assert!(!baseline.system_text.0.contains(body));
            assert!(!baseline.user_text.0.contains(body));
            selection
                .system_modules
                .0
                .push(id.module_reference(&support::kinds()).unwrap());
            assert_eq!(
                curriculum::startup::compose(&registry, &records, &selection).unwrap_err(),
                Refusal::InvalidRequest(RequestFault::WrongPlacement(ModuleSelector(id.into())))
            );
            selection.system_modules.0.pop();
        }
    }

    /// Spirit and intent in the first root, and one `vision:notes` module
    /// declared in `root` as `declared` at `file`.
    fn notes(root: usize, declared: &str, file: &str) -> Sources {
        notes_at(root, declared, &format!("vision/notes/{file}"))
    }

    fn notes_at(root: usize, declared: &str, path: &str) -> Sources {
        let sources = Sources::empty();
        sources.write(0, "spirit/core/0.md", "Spirit.\n");
        sources.write(0, "intent/seat/0.md", "Intent.\n");
        sources.write(root, path, "Notes.\n");
        let base = "{ { Spirit core Single.0 } «spirit/core/0.md» } \
                    { { Intent seat Single.0 } «intent/seat/0.md» }";
        let module = format!("{{ {{ Vision notes {declared} }} «{path}» }}");
        if root == 0 {
            sources.write(0, "modules.datom", &format!("[ {base} {module} ]"));
        } else {
            sources.write(0, "modules.datom", &format!("[ {base} ]"));
            sources.write(root, "modules.datom", &format!("[ {module} ]"));
        }
        sources
    }

    fn matched(
        sources: &Sources,
        registry: &SkillRegistry,
        notes: &str,
    ) -> MatchedStartupComposition {
        let records = sources.directory.path().join("records");
        fs::create_dir_all(&records).unwrap();
        let declared = |selector: &str, startup_placement| DeclaredSelector {
            module_selector: ModuleSelector(selector.into()),
            startup_placement,
        };
        curriculum::compose_matched_startup(
            registry,
            &records,
            MatchedStartupSelection {
                caller_faculty: CallerFaculty {
                    faculty_role: FacultyRole("Code".into()),
                    faculty_domain: FacultyDomain("Curriculum".into()),
                },
                target: Target::Codex,
                declared_selector_vector: vec![
                    declared("spirit:core:0", StartupPlacement::System),
                    declared("intent:seat:0", StartupPlacement::System),
                    declared(notes, StartupPlacement::User),
                ],
                flow_id_vector: Vec::new(),
            },
        )
        .unwrap()
    }

    #[test]
    fn grouped_paths_preserve_identity_and_rendering_but_report_the_actual_source() {
        for (declaration, previous, grouped, selector) in [
            (
                "Number.{ 0 1 2 }",
                "vision:notes:0.1.2.md",
                "vision/notes_0.1.2.md",
                "vision:notes:0.1.2",
            ),
            (
                "Single.2",
                "vision/notes/2.md",
                "vision/notes_2.md",
                "vision:notes:2",
            ),
        ] {
            let old = notes_at(0, declaration, previous);
            let new = notes_at(0, declaration, grouped);
            let old = matched(&old, &old.read().unwrap(), selector);
            let registry = new.read().unwrap();
            let new = matched(&new, &registry, selector);
            assert_eq!(old.selector_mapping_vector, new.selector_mapping_vector);
            assert_eq!(old.user_payload_sha256, new.user_payload_sha256);
            let old = &old.user_parts.0[0];
            let new = &new.user_parts.0[0];
            assert_eq!(old.native_part_text, new.native_part_text);
            assert_eq!(new.context_provenance.source_relative_path.0, grouped);
            assert_eq!(
                new.context_provenance
                    .module_identity
                    .authored_identity_text(std::path::Path::new(grouped))
                    .as_deref(),
                Some(selector)
            );
            assert_eq!(
                registry.resolved_sources(&[selector.into()]).unwrap()[0]
                    .source_relative_path
                    .0,
                grouped
            );
        }
    }

    #[test]
    fn grouped_paths_must_match_every_part_of_the_declaration() {
        for path in [
            "intent/notes_0.1.2.md",
            "vision/other_0.1.2.md",
            "vision/notes_0.1.3.md",
            "vision/notes_0.01.2.md",
            "vision/notes_0.md",
            "vision/notes/notes_0.1.2.md",
            "vision//notes_0.1.2.md",
            "notes_0.1.2.md",
        ] {
            let source = notes_at(0, "Number.{ 0 1 2 }", path);
            let SourceFailure::InvalidSource(failure) = crate::support::refused(source.read())
            else {
                panic!("expected an invalid source for {path}");
            };
            assert_eq!(
                failure.source_fault,
                SourceFault::MisnamedFile(MisnamedFile_Data {
                    module_selector: ModuleSelector("vision:notes:0.1.2".into()),
                    module_file: ModuleFile(path.into()),
                })
            );
        }
    }

    #[test]
    fn a_renamed_legacy_singleton_is_admitted_with_its_written_id_in_another_root() {
        let old = notes(0, "Single.2", "2.md");
        let renamed = notes(1, "Single.2", "2.0.0.md");
        let old_registry = old.read().unwrap();
        let renamed_registry = renamed.read().unwrap();
        assert!(old_registry.reports().is_empty());
        assert!(renamed_registry.reports().is_empty());
        assert_eq!(names(&old_registry, "vision:notes:2"), ["vision:notes:2"]);
        assert_eq!(
            names(&renamed_registry, "vision:notes:2"),
            ["vision:notes:2"]
        );
        let listed = |registry: &SkillRegistry| {
            registry
                .listed_modules()
                .unwrap()
                .into_iter()
                .find(|module| {
                    module.module_identity
                        == "vision:notes:2".module_identity(&support::kinds()).unwrap()
                })
                .unwrap()
        };
        assert!(
            listed(&old_registry)
                .module_file
                .0
                .ends_with("/psyche/vision/notes/2.md")
        );
        assert!(
            listed(&renamed_registry)
                .module_file
                .0
                .ends_with("/mind/vision/notes/2.0.0.md")
        );
        let old = matched(&old, &old_registry, "vision:notes:2");
        let renamed = matched(&renamed, &renamed_registry, "vision:notes:2");
        let bytes = |composition: &MatchedStartupComposition| {
            composition
                .user_parts
                .0
                .iter()
                .map(|part| {
                    (
                        part.native_part_text.clone(),
                        part.native_part_sha256.clone(),
                        part.composition_ordinal,
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(bytes(&old), bytes(&renamed));
        assert_eq!(old.selector_mapping_vector, renamed.selector_mapping_vector);
        assert_eq!(old.user_payload_sha256, renamed.user_payload_sha256);
        let text = &renamed.user_parts.0[0].native_part_text.0;
        assert!(text.contains("Module IDs: vision:notes:2\n\n"), "{text}");
        assert_eq!(
            text.matches("# { Vision notes 2.0.0 }").count(),
            1,
            "{text}"
        );
        let provenance = &renamed.user_parts.0[0].context_provenance;
        assert_eq!(
            provenance.module_identity,
            "vision:notes:2.0.0"
                .module_identity(&support::kinds())
                .unwrap()
        );
        assert_eq!(provenance.source_relative_path.0, "vision/notes/2.0.0.md");
        assert_eq!(
            old.user_parts.0[0]
                .context_provenance
                .source_relative_path
                .0,
            "vision/notes/2.md"
        );
    }

    #[test]
    fn an_explicit_zero_suffix_keeps_its_dotted_written_id() {
        let sources = notes(0, "Number.{ 2 0 0 }", "2.0.0.md");
        let registry = sources.read().unwrap();
        assert_eq!(
            names(&registry, "vision:notes:2.0.0"),
            ["vision:notes:2.0.0"]
        );
        let composed = matched(&sources, &registry, "vision:notes:2.0.0");
        let text = &composed.user_parts.0[0].native_part_text.0;
        assert!(
            text.contains("Module IDs: vision:notes:2.0.0\n\n"),
            "{text}"
        );
        assert_eq!(
            text.matches("# { Vision notes 2.0.0 }").count(),
            1,
            "{text}"
        );
    }

    #[test]
    fn the_declared_file_alone_is_read_when_both_spellings_exist() {
        let sources = notes(0, "Single.2", "2.0.0.md");
        sources.write(0, "vision/notes/2.md", "Stale.\n");
        let registry = sources.read().unwrap();
        let composed = matched(&sources, &registry, "vision:notes:2");
        let text = &composed.user_parts.0[0].native_part_text.0;
        assert!(text.contains("Notes."), "{text}");
        assert!(!text.contains("Stale."), "{text}");
        assert_eq!(
            composed.user_parts.0[0]
                .context_provenance
                .source_relative_path
                .0,
            "vision/notes/2.0.0.md"
        );
    }

    #[test]
    fn a_legacy_alias_and_its_spellings_collide_at_admission() {
        let renamed = (
            "[ { { Vision notes Single.2 } «vision/notes/2.0.0.md» } ]",
            "vision/notes/2.0.0.md",
        );
        let legacy = (
            "[ { { Vision notes Single.2 } «vision/notes/2.md» } ]",
            "vision/notes/2.md",
        );
        let explicit = (
            "[ { { Vision notes Number.{ 2 0 0 } } «vision/notes/2.0.0.md» } ]",
            "vision/notes/2.0.0.md",
        );
        for (declarations, duplicate) in [
            ([renamed, explicit], "vision:notes:2.0.0"),
            ([explicit, renamed], "vision:notes:2"),
            ([legacy, renamed], "vision:notes:2"),
        ] {
            let sources = Sources::empty();
            for (root, (declaration, path)) in declarations.into_iter().enumerate() {
                sources.write(root, path, "Body.\n");
                sources.write(root, "modules.datom", declaration);
            }
            assert_eq!(
                sources.read().unwrap_err(),
                SourceFailure::DuplicateModule(
                    duplicate.module_identity(&support::kinds()).unwrap()
                )
            );
        }
    }

    fn names(registry: &SkillRegistry, id: &str) -> Vec<String> {
        registry
            .expand_skills(&[id.into()])
            .unwrap()
            .into_iter()
            .map(|skill| skill.name)
            .collect()
    }

    fn fixture() -> Sources {
        let sources = Sources::empty();
        sources.write(
            0,
            "modules.datom",
            "[ { { Spirit core Single.0 } «spirit/core/0.md» }
               { { Intent seat Single.0 } «intent/seat/0.md» }
               { { Vision flow-nexus Single.2 } «vision/flow-nexus/2.md» }
               { { Vision flow-nexus Number.{ 2 3 5 } } «vision/flow-nexus/2.3.5.md» }
               { { Vision triple-only Number.{ 5 0 0 } } «vision/triple-only/5.0.0.md» }
               { { Vision entry Single.0 } «vision/entry/0.md» } ]",
        );
        for (path, body) in [
            ("spirit/core/0.md", "Spirit.\n"),
            ("intent/seat/0.md", "Intent.\n"),
            ("vision/flow-nexus/2.md", "Legacy.\n"),
            ("vision/flow-nexus/2.3.5.md", "Explicit.\n"),
            ("vision/triple-only/5.0.0.md", "Explicit zero suffix.\n"),
            // A dotted file is not admitted simply by existing on disk.
            ("vision/unlisted/2.3.5.md", "Undeclared.\n"),
            (
                "vision/entry/0.md",
                "---\ndependencies: [vision:flow-nexus:2.3]\n---\nEntry.\n",
            ),
        ] {
            sources.write(0, path, body);
        }
        sources
    }

    #[test]
    fn lookup_selects_newest_point_and_ignores_undeclared_files() {
        let sources = fixture();
        let registry = sources.read().unwrap();
        assert_eq!(
            names(&registry, "vision:flow-nexus:2"),
            ["vision:flow-nexus:2.3.5"]
        );
        assert_eq!(
            names(&registry, "vision:entry:0"),
            ["vision:flow-nexus:2.3.5", "vision:entry:0"]
        );
        for id in ["vision:flow-nexus:2.3.5", "vision:triple-only:5.0.0"] {
            assert_eq!(names(&registry, id), [id]);
        }
        assert_eq!(
            names(&registry, "vision:flow-nexus:2.0.0"),
            ["vision:flow-nexus:2"]
        );
        assert_eq!(
            names(&registry, "vision:triple-only:5"),
            ["vision:triple-only:5.0.0"]
        );
        assert_eq!(
            registry
                .expand_skills(&["vision:unlisted:2.3.5".into()])
                .unwrap_err(),
            Refusal::UnknownModule(
                "vision:unlisted:2.3.5"
                    .module_reference(&support::kinds())
                    .unwrap()
            )
        );
        for id in ["vision:flow-nexus:1-3", "vision:flow-nexus:all"] {
            assert_eq!(
                registry.expand_skills(&[id.into()]).unwrap_err(),
                Refusal::InvalidRequest(RequestFault::InvalidSelector(ModuleSelector(id.into())))
            );
        }
    }

    #[test]
    fn startup_preserves_prompt_ids_and_provenance_through_typed_selection_and_dependency() {
        let sources = fixture();
        let registry = sources.read().unwrap();
        let records = sources.directory.path().join("records");
        fs::create_dir(&records).unwrap();
        let selection = startup_selection(
            "{ { Code Curriculum } Codex
               [ { Spirit core Single.0 } { Intent seat Single.0 } ]
               [ { Vision flow-nexus Single.2 } { Vision flow-nexus Exact.{ 2 0 0 } }
                 { Vision flow-nexus Pair.{ 2 3 } } { Vision entry Single.0 } ] [] }",
        );
        let result = curriculum::startup::compose(&registry, &records, &selection).unwrap();
        let intended = [
            ("spirit:core:0", "spirit/core/0.md"),
            ("intent:seat:0", "intent/seat/0.md"),
            ("vision:flow-nexus:2.3.5", "vision/flow-nexus/2.3.5.md"),
            ("vision:flow-nexus:2", "vision/flow-nexus/2.md"),
            ("vision:entry:0", "vision/entry/0.md"),
        ];
        assert_eq!(result.context_provenance_vector.len(), intended.len());
        for (module, (id, path)) in result.context_provenance_vector.iter().zip(intended) {
            assert_eq!(
                module.module_identity,
                id.module_identity(&support::kinds()).unwrap()
            );
            assert_eq!(module.source_relative_path.0, path);
            assert_eq!(
                module.source_sha256.0,
                format!(
                    "{:x}",
                    Sha256::digest(fs::read(sources.roots[0].join(path)).unwrap())
                )
            );
            let text = if id.starts_with("vision:") {
                &result.user_text.0
            } else {
                &result.system_text.0
            };
            let heading = match id {
                "spirit:core:0" => "# { Spirit core 0.0.0 }",
                "intent:seat:0" => "# { Intent seat 0.0.0 }",
                "vision:flow-nexus:2.3.5" => "# { Vision flow-nexus 2.3.5 }",
                "vision:flow-nexus:2" => "# { Vision flow-nexus 2.0.0 }",
                "vision:entry:0" => "# { Vision entry 0.0.0 }",
                _ => unreachable!(),
            };
            assert_eq!(text.matches(heading).count(), 1, "{id}");
            assert!(!text.contains("<!-- module:"));
            assert!(!text.contains("<!-- end-module:"));
        }
        assert!(result.user_text.0.contains(
            "Module IDs: vision:flow-nexus:2.3.5, vision:flow-nexus:2, vision:entry:0\n\n"
        ));

        let mut malformed = selection;
        malformed.user_modules.0[1].reference_version = ReferenceVersion::Exact(Number {
            version: Version(2),
            subversion: Subversion(3),
            revision: Revision(-5),
        });
        let error = curriculum::startup::compose(&registry, &records, &malformed).unwrap_err();
        assert_eq!(
            error,
            Refusal::InvalidRequest(RequestFault::InvalidReference(
                malformed.user_modules.0[1].clone()
            ))
        );
    }

    #[test]
    fn roles_use_the_same_typed_prefix_but_return_concrete_provenance_without_spans() {
        use curriculum::generated::Roles;
        let sources = fixture();
        let registry = sources.read().unwrap();
        let role = Potential::<Roles>::from(
            "{ { Vision model-roles Single.0 } { models.datom [ Configure Models ] }
                [ { CodexAgent [ Sol ] } ]
                [ { worker CodexAgent Model.Sol High Restricted
                { Spirit core Single.0 } [ { Vision flow-nexus Pair.{ 2 3 } } ]
                Inherit Any } ] }",
        )
        .actualize(&mut Budget {
            remaining: 8192,
            reader: ReaderBudget::try_from(8192).unwrap(),
            depth: 0,
            maximum_depth: 64,
        })
        .unwrap();
        let models = curriculum::model_table::ModelTable::assembled(
            Ok(curriculum::generated::ModelRolesTable(vec![])),
            Ok(curriculum::generated::ConfiguredModels(vec![
                curriculum::generated::ConfigureModel {
                    model_name: signal_curriculum_nexus::ModelName("Sol".into()),
                    model_id: signal_curriculum_nexus::ModelId("sol".into()),
                },
            ])),
            &role,
        );
        let result = curriculum::roles::compose(
            &registry,
            &role,
            &models,
            &RoleSelection {
                role_name: RoleName("worker".into()),
                surface: Surface::CodexAgent,
            },
        )
        .unwrap();
        let [description, context] = result.context_provenance_vector.as_slice() else {
            panic!("expected exactly the description and the concrete context");
        };
        assert_eq!(
            description.module_identity.identity_text().unwrap(),
            "spirit:core:0.0.0"
        );
        assert_eq!(
            context.module_identity.identity_text().unwrap(),
            "vision:flow-nexus:2.3.5"
        );
        assert_eq!(context.source_relative_path.0, "vision/flow-nexus/2.3.5.md");
        assert_eq!(
            context.source_sha256.0,
            format!("{:x}", Sha256::digest("Explicit.\n"))
        );
        assert!(matches!(
            description.context_rendering,
            signal_curriculum_nexus::ContextRendering::SeparateDescription
        ));
        assert_eq!(
            result.context_text.0,
            concat!(
                "These are your skills, given here; do not reload them.\n\n",
                "Module IDs: vision:flow-nexus:2.3.5\n\n",
                "# { Vision flow-nexus 2.3.5 }\n\nExplicit.\n"
            )
        );
    }

    #[test]
    fn markdown_frames_mixed_names_and_nests_body_headings_below_the_opening() {
        use signal_curriculum_nexus::{ContextRendering, StartupPlacement};
        let sources = fixture();
        let legacy_body = concat!(
            "## H2 starts a body with no description. Cuerpo.\n",
            "# A body H1\n",
            "```markdown\n# { Vision flow-nexus Number.{ 2 3 5 } }\n```\n",
            "# { Vision flow-nexus Number.{ 2 3 5 } }\n",
            "```markdown\n# { Vision flow-nexus 2.3.5 }\n```\n",
            "# { Vision flow-nexus 2.0.0 }\n## Body H2 shaped as a description.\n"
        );
        sources.write(0, "vision/flow-nexus/2.md", legacy_body);
        sources.write(
            0,
            "vision/flow-nexus/2.3.5.md",
            "---\ndescription: Descripción.\n---\nFinal body without LF.",
        );
        let registry = sources.read().unwrap();
        let records = sources.directory.path().join("records");
        fs::create_dir(&records).unwrap();
        let selection = startup_selection(
            "{ { Code Curriculum } Codex
               [ { Spirit core Single.0 } { Intent seat Single.0 } ]
               [ { Vision flow-nexus Exact.{ 2 0 0 } }
                 { Vision flow-nexus Exact.{ 2 3 5 } } ] [] }",
        );
        let result = curriculum::startup::compose(&registry, &records, &selection).unwrap();
        let nested_body = concat!(
            "#### H2 starts a body with no description. Cuerpo.\n",
            "### A body H1\n",
            "```markdown\n# { Vision flow-nexus Number.{ 2 3 5 } }\n```\n",
            "### { Vision flow-nexus Number.{ 2 3 5 } }\n",
            "```markdown\n# { Vision flow-nexus 2.3.5 }\n```\n",
            "### { Vision flow-nexus 2.0.0 }\n#### Body H2 shaped as a description.\n"
        );
        let legacy = format!("# {{ Vision flow-nexus 2.0.0 }}\n\n{nested_body}");
        let exact = "# { Vision flow-nexus 2.3.5 }\n\n## Descripción.\n\nFinal body without LF.";
        assert_eq!(
            result.user_text.0,
            format!(
                "These are your skills, given here; do not reload them.\n\nModule IDs: vision:flow-nexus:2, vision:flow-nexus:2.3.5\n\n{legacy}\n\n{exact}"
            )
        );
        let user_rows: Vec<_> = result
            .context_provenance_vector
            .iter()
            .filter(|row| row.startup_placement == StartupPlacement::User)
            .collect();
        assert_eq!(user_rows.len(), 2);
        for (ordinal, ((row, segment), description)) in user_rows
            .into_iter()
            .zip([legacy.as_str(), exact])
            .zip([None, Some("Descripción.")])
            .enumerate()
        {
            assert_eq!(row.integer, ordinal as i64);
            let ContextRendering::Markdown(checked) = &row.context_rendering else {
                panic!("startup provenance must cover a Markdown segment");
            };
            assert_eq!(
                checked
                    .rendered_description_option
                    .as_ref()
                    .map(|text| text.0.as_str()),
                description
            );
            assert_eq!(checked.segment_byte_length.0, segment.len() as i64);
            assert_eq!(
                checked.segment_sha256.0,
                format!("{:x}", Sha256::digest(segment.as_bytes()))
            );
        }
    }

    fn startup_selection(text: &str) -> StartupSelection {
        Potential::<StartupSelection>::from(text)
            .actualize(&mut Budget {
                remaining: 8192,
                reader: ReaderBudget::try_from(8192).unwrap(),
                depth: 0,
                maximum_depth: 64,
            })
            .unwrap()
    }
}
