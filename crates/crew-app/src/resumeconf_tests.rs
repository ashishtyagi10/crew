use super::*;
use crate::config::CrewConfig;

const RULE: &str = r#"
[resume]
enabled = false

[resume.trust.vim]
command = [["vim", "nvim"], "<name>"]
except = "run"

[resume.trust.vim.flags]
"-R" = "keep"
"-S" = { action = "keep", values = 1 }
"#;

#[test]
fn a_default_config_writes_no_rules_and_the_section_round_trips() {
    let text = CrewConfig::default().to_toml_str();
    assert!(
        !text.contains("trust"),
        "built-in rules leaked into the file:\n{text}"
    );
    let mut c = CrewConfig::from_toml_str(&format!("font_size = 19.0\n{RULE}"));
    assert!(c.resume.trust.contains_key("vim"), "the rule was not read");
    c.resume.set_skip_permissions("drop");
    let text = c.to_toml_str();
    assert!(!text.is_empty());
    let back = CrewConfig::from_toml_str(&text);
    assert_eq!(back.resume, c.resume, "through load and clamp:\n{text}");
    assert_eq!(back.font_size, 19.0);
    let rules = crate::resumecompile::compile_all(&back.resume, &crate::resumepath::Host::here());
    assert!(rules.1.is_empty(), "{:?}", rules.1);
    assert!(rules.0.iter().any(|r| r.name == "vim"));
}

/// A rule table of the wrong shape (the plan's first draft spelled flags as
/// keep/drop lists) leaves that rule out; the rest of the config loads, and
/// the table is written back as it was, for the user to fix.
#[test]
fn a_wrong_shaped_rule_does_not_cost_the_rest_of_the_config() {
    let text = "font_size = 19.0\n[resume.trust.claude]\nflags.keep = [\"--model=1\"]\n";
    let c = CrewConfig::from_toml_str(text);
    assert_eq!(c.font_size, 19.0, "the whole config fell back to defaults");
    let host = crate::resumepath::Host::here();
    let (rules, warn) = crate::resumecompile::compile_all(&c.resume, &host);
    assert!(!rules.iter().any(|r| r.name == "claude"));
    assert_eq!(warn.len(), 1, "{warn:?}");
    let again = CrewConfig::from_toml_str(&c.to_toml_str());
    assert_eq!(again.resume.trust, c.resume.trust, "the table was not kept");
}

#[test]
fn an_old_file_without_the_section_resumes_with_the_built_in_rules() {
    let c = CrewConfig::from_toml_str("font_size = 14.0\n");
    assert_eq!(c.resume, ResumeConfig::default());
    assert!(c.resume.enabled && c.resume.defaults);
}

/// A whole claude rule of the user's that never reads flags stays that
/// way: writing `flags` into it would refuse every other flag.
#[test]
fn the_switch_leaves_a_whole_rule_without_flags_alone() {
    let mut c = ResumeConfig::default();
    c.trust.insert(
        "claude".into(),
        toml::from_str("command = [\"claude\", \"--resume\", \"<uuid>\"]").unwrap(),
    );
    let before = c.clone();
    assert_eq!(c.skip_permissions(), "drop");
    c.set_skip_permissions("keep");
    assert_eq!(c, before);
}
