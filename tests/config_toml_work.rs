//! Tests of the settings in `todo.toml` for checks, detail and file scopes: their defaults, and the line
//! of a bad value.

mod common;

use todo::ops::OpsConfig;

#[test]
fn verify_settings_have_their_defaults_and_bad_values_are_refused_with_the_line() {
    // T-158 (R-VERIFY-1, R-VERIFY-2): the defaults of the verify settings.
    let def = OpsConfig::default();
    assert!(def.verify_enabled);
    assert_eq!(def.verify_when, todo::ops::VerifyWhen::Done);
    assert_eq!(def.verify_timeout_seconds, 300);
    assert_eq!(def.verify_attempts, 3);
    assert!(def.verify_shell.is_empty());

    let set = OpsConfig::from_toml_str(
        "verify = false\nverify_when = \"wave\"\nverify_timeout_seconds = 5\nverify_attempts = 2\nverify_shell = [\"sh\", \"-c\"]\n",
    )
    .unwrap();
    assert!(!set.verify_enabled);
    assert_eq!(set.verify_when, todo::ops::VerifyWhen::Wave);
    assert_eq!(set.verify_timeout_seconds, 5);
    assert_eq!(set.verify_attempts, 2);
    assert_eq!(set.verify_shell, vec!["sh", "-c"]);

    // Each bad value is refused, and the error names its line in todo.toml.
    for (text, line) in [
        ("verify = 1\n", 1),
        ("verify_when = \"later\"\n", 1),
        ("\nverify_timeout_seconds = 0\n", 2),
        ("verify_attempts = 0\n", 1),
        ("verify_shell = \"sh\"\n", 1),
    ] {
        let err = OpsConfig::from_toml_str(text).unwrap_err();
        assert_eq!(err.code, todo::error::ErrorCode::BadValue, "{text:?}");
        assert_eq!(err.details.line, Some(line), "{text:?}: {}", err.message);
    }
}

#[test]
fn detail_settings_have_their_defaults_and_bad_values_are_refused_with_the_line() {
    // T-153 (R-DETAIL-2, R-CFG-2): the target level and the file limit of the detail rule.
    let def = OpsConfig::default();
    assert_eq!(def.target_rank(), 0, "the lowest level by default");
    assert_eq!(def.level1_max_files, 3);
    assert!(def.todo_folder.is_none(), "not loaded from a file");

    // Without its own target, a project's target is the first of its difficulties.
    let own = OpsConfig::from_toml_str("difficulties = [\"easy\", \"hard\"]\n").unwrap();
    assert_eq!(own.target_rank(), 0);
    assert!(own.target_set.is_none());

    // A target is kept in the spelling of `difficulties`, whatever the case written.
    let raised = OpsConfig::from_toml_str(
        "difficulties = [\"easy\", \"hard\"]\ntarget_difficulty = \"HARD\"\nlevel1_max_files = 5\n",
    )
    .unwrap();
    assert_eq!(raised.target_rank(), 1);
    assert_eq!(raised.target_set.as_deref(), Some("hard"));
    assert_eq!(raised.level1_max_files, 5);

    // Each bad value is refused, and the error names its line in todo.toml.
    for (text, line) in [
        ("target_difficulty = \"6\"\n", 1),
        (
            "difficulties = [\"easy\"]\n\ntarget_difficulty = \"medium\"\n",
            3,
        ),
        ("target_difficulty = 2\n", 1),
        ("level1_max_files = 0\n", 1),
        ("\nlevel1_max_files = \"3\"\n", 2),
    ] {
        let err = OpsConfig::from_toml_str(text).unwrap_err();
        assert_eq!(err.code, todo::error::ErrorCode::BadValue, "{text:?}");
        assert_eq!(err.details.line, Some(line), "{text:?}: {}", err.message);
    }
}

#[test]
fn verify_jobs_and_shared_files_parse_with_their_defaults() {
    // T-325 (R-VERIFY-9, R-SCOPE-5): the parallel verify setting and the files that may be shared.
    let def = OpsConfig::default();
    assert_eq!(def.verify_jobs, 1);
    assert!(def.shared_files.is_empty());

    let set = OpsConfig::from_toml_str(
        "verify_jobs = 4\nshared_files = [\"src/lib.rs\", \"frame/messages/\"]\n",
    )
    .unwrap();
    assert_eq!(set.verify_jobs, 4);
    assert_eq!(set.shared_files.len(), 2);
    assert_eq!(
        set.shared_files[0],
        todo::ops::scope::parse_files("src/lib.rs")[0]
    );
}

#[test]
fn bad_verify_jobs_and_shared_files_are_refused_with_their_line() {
    // T-325 (R-VERIFY-9, R-SCOPE-5): each bad value is refused, and the error names its line.
    let zero = OpsConfig::from_toml_str("verify_jobs = 0\n").unwrap_err();
    assert_eq!(zero.code, todo::error::ErrorCode::BadValue);
    assert_eq!(zero.details.line, Some(1), "{}", zero.message);

    let not_list = OpsConfig::from_toml_str("shared_files = \"src/lib.rs\"\n").unwrap_err();
    assert_eq!(not_list.code, todo::error::ErrorCode::BadValue);
    assert_eq!(not_list.details.line, Some(1), "{}", not_list.message);

    let outside = OpsConfig::from_toml_str("\nshared_files = [\"../other/lib.rs\"]\n").unwrap_err();
    assert_eq!(outside.code, todo::error::ErrorCode::BadValue);
    assert_eq!(outside.details.line, Some(2), "{}", outside.message);
    assert!(
        outside.message.contains("leaves the folder"),
        "got: {}",
        outside.message
    );

    let absolute = OpsConfig::from_toml_str("shared_files = [\"C:/abs/lib.rs\"]\n").unwrap_err();
    assert_eq!(absolute.details.line, Some(1), "{}", absolute.message);
    assert!(
        absolute.message.contains("is absolute"),
        "got: {}",
        absolute.message
    );
}

#[test]
fn always_in_scope_parses_and_replaces_its_default() {
    // T-351 (R-SCOPE-11): the files every commit may change; the folder DOSSIER/ by default.
    let def = OpsConfig::default();
    assert_eq!(
        def.always_in_scope,
        todo::ops::scope::parse_files("DOSSIER/")
    );

    let set =
        OpsConfig::from_toml_str("always_in_scope = [\"docs/log/\", \"CHANGELOG.md\"]\n").unwrap();
    assert_eq!(set.always_in_scope.len(), 2);
    assert_eq!(
        set.always_in_scope[0],
        todo::ops::scope::parse_files("docs/log/")[0]
    );
    assert_eq!(
        set.always_in_scope[1],
        todo::ops::scope::parse_files("CHANGELOG.md")[0]
    );

    // An empty list replaces the default with nothing.
    let none = OpsConfig::from_toml_str("always_in_scope = []\n").unwrap();
    assert!(none.always_in_scope.is_empty());
}

#[test]
fn bad_always_in_scope_is_refused_with_its_line() {
    // T-351 (R-SCOPE-11): each bad value is refused, and the error names its line and the setting.
    let not_list = OpsConfig::from_toml_str("always_in_scope = \"DOSSIER/\"\n").unwrap_err();
    assert_eq!(not_list.code, todo::error::ErrorCode::BadValue);
    assert_eq!(not_list.details.line, Some(1), "{}", not_list.message);
    assert!(
        not_list.message.contains("always_in_scope"),
        "got: {}",
        not_list.message
    );

    let outside = OpsConfig::from_toml_str("\nalways_in_scope = [\"../other/\"]\n").unwrap_err();
    assert_eq!(outside.code, todo::error::ErrorCode::BadValue);
    assert_eq!(outside.details.line, Some(2), "{}", outside.message);
    assert!(
        outside.message.contains("leaves the folder"),
        "got: {}",
        outside.message
    );
    assert!(
        outside.message.contains("always_in_scope"),
        "got: {}",
        outside.message
    );

    let absolute = OpsConfig::from_toml_str("always_in_scope = [\"C:/abs/\"]\n").unwrap_err();
    assert_eq!(absolute.details.line, Some(1), "{}", absolute.message);
    assert!(
        absolute.message.contains("is absolute"),
        "got: {}",
        absolute.message
    );
    assert!(
        absolute.message.contains("always_in_scope"),
        "got: {}",
        absolute.message
    );
}
