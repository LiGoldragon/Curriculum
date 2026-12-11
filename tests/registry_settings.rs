//! The environment's settings, each refused by the setting at fault.
//!
//! The environment of one process cannot be changed by safe code, so each case
//! runs this test binary again on the probe alone, with exactly the settings the
//! case names, and the probe compares what the registry's configuration refuses with.
use curriculum::registry::SourceConfiguration;
use signal_curriculum_nexus::{RegistryFailure, Setting};
use std::{
    ffi::OsString,
    os::unix::ffi::OsStringExt,
    process::{Command, Stdio},
};

const CASE: &str = "CURRICULUM_SETTINGS_CASE";

fn setting(name: &str, value: &str) -> (String, OsString) {
    (name.to_owned(), value.into())
}

fn layout() -> (String, OsString) {
    setting("CURRICULUM_CONTEXT_LAYOUT", "2")
}

fn psyche() -> (String, OsString) {
    setting("CURRICULUM_PSYCHES_REPOSITORY_DIR", "/psyche")
}

fn mind() -> (String, OsString) {
    setting("CURRICULUM_MIND_CONTEXT_DIR", "/mind")
}

fn field() -> (String, OsString) {
    setting("CURRICULUM_FIELD_CONTEXT_DIR", "/field")
}

fn refresh() -> (String, OsString) {
    setting("CURRICULUM_CONTEXT_REFRESH_PROGRAM", "/refresh")
}

/// The settings the environment holds, and what the configuration is refused with.
struct Case {
    settings: Vec<(String, OsString)>,
    expected: Option<RegistryFailure>,
}

fn case(settings: Vec<(String, OsString)>, expected: Option<RegistryFailure>) -> Case {
    Case { settings, expected }
}

fn cases() -> Vec<Case> {
    vec![
        case(
            vec![],
            Some(RegistryFailure::Unsupported(Setting::ContextLayout)),
        ),
        case(
            vec![setting("CURRICULUM_CONTEXT_LAYOUT", "3")],
            Some(RegistryFailure::Unsupported(Setting::ContextLayout)),
        ),
        case(
            vec![layout()],
            Some(RegistryFailure::Unset(Setting::PsycheRepository)),
        ),
        case(
            vec![layout(), psyche()],
            Some(RegistryFailure::Unset(Setting::MindContext)),
        ),
        case(
            vec![layout(), psyche(), mind()],
            Some(RegistryFailure::Unset(Setting::FieldContext)),
        ),
        case(
            vec![layout(), psyche(), mind(), field()],
            Some(RegistryFailure::Unset(Setting::RefreshProgram)),
        ),
        case(
            vec![
                layout(),
                psyche(),
                mind(),
                field(),
                (
                    "CURRICULUM_CONTEXT_REFRESH_PROGRAM".to_owned(),
                    OsString::from_vec(vec![0xff, 0xfe]),
                ),
            ],
            Some(RegistryFailure::Unsupported(Setting::RefreshProgram)),
        ),
        case(vec![layout(), psyche(), mind(), field(), refresh()], None),
    ]
}

#[test]
fn each_setting_at_fault_is_refused_by_name() {
    for (index, Case { settings, expected }) in cases().into_iter().enumerate() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "probe", "--nocapture"])
            .stdout(Stdio::null())
            .env_clear()
            .envs(settings)
            .env(CASE, index.to_string())
            .status()
            .unwrap();
        assert!(status.success(), "case {index}: {expected:?}");
    }
}

/// The child of the case above; alone it checks nothing.
#[test]
fn probe() {
    let Some(index) = std::env::var_os(CASE) else {
        return;
    };
    let index: usize = index.to_str().unwrap().parse().unwrap();
    let Case { expected, .. } = cases().swap_remove(index);
    assert_eq!(SourceConfiguration::from_environment().err(), expected);
}
