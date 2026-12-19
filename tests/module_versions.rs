mod support;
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
