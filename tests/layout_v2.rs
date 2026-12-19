mod support;

#[test]
fn versioned_identity_validation_has_no_implicit_or_alias_form() {
    use curriculum::registry::valid_id;
    for id in [
        "vision:topic:0",
        "knowledge:a-b:42",
        "spirit:core:1",
        "vision:topic:0.1.2",
    ] {
        assert!(valid_id(id, &support::kinds()), "{id}");
    }
    for id in [
        "vision:topic",
        "vision-topic-0",
        "vision-topic:0",
        "vision:topic:",
        "vision:topic:00",
        "vision:topic:01",
        "vision:topic:0-0",
        "vision:topic:0-1",
        "vision:topic:all",
        "vision:topic:0.1",
        "vision:topic:2-1",
        "vision:topic:00-1",
        "vision:topic:0-01",
        "vision:topic:0-1-2",
        "vision:topic:-1",
        "vision:topic:+1",
        "vision:topic:latest",
        "vision:topic:0:1",
        "vision:Topic:0",
        "vision::0",
        "unknown:topic:0",
        "vision:../topic:0",
        "vision:topic:١",
    ] {
        assert!(!valid_id(id, &support::kinds()), "{id}");
    }
}
