use super::*;
use crate::broker::session::toolmemo::Picker;

use super::super::approval::Requester;
use super::super::toolcall::ToolRunner;

fn host() -> Arc<Mutex<crate::mcp::McpHost>> {
    Arc::new(Mutex::new(crate::mcp::McpHost::default()))
}

/// The gate is in the path, and with a person at the keyboard it changes nothing: a read
/// still reads. (Ledger is None here so the suite never writes the user's audit file.)
#[test]
fn a_read_still_runs_for_everyone() {
    for who in [
        Requester::LocalPane,
        Requester::Channel("telegram:me".into()),
        Requester::Trigger("nightly".into()),
    ] {
        let t = SessionTools::for_requester(host(), true, who.clone());
        assert!(
            t.call("sys", "list_dir", "{}").is_ok(),
            "a directory listing changes nothing, so {who:?} may do it"
        );
    }
}

/// The behaviour that will matter the moment Telegram lands: a request with no human
/// watching cannot fire a shell command just because it asked nicely.
#[test]
fn a_channel_cannot_run_a_shell_command_without_approval() {
    let t = SessionTools::for_requester(host(), true, Requester::Channel("telegram:me".into()));
    let err = t
        .call("sys", "run", r#"{"cmd": "echo should-not-run"}"#)
        .expect_err("an irreversible call from a channel must not just run");
    assert!(err.contains("needs approval"), "{err}");
    assert!(
        err.contains("telegram:me"),
        "the refusal says who would be asked: {err}"
    );
}

/// The 3am case, end to end through the real tool path.
#[test]
fn a_trigger_cannot_run_a_shell_command_at_all() {
    let t = SessionTools::for_requester(host(), true, Requester::Trigger("nightly".into()));
    let err = t
        .call("sys", "run", r#"{"cmd": "echo should-not-run"}"#)
        .expect_err("a trigger has nobody to ask");
    assert!(err.contains("cannot be undone"), "{err}");
}

/// A file crew runs by itself is a command a step later (`trustpath`): refused through the real
/// tool path before the file is touched or a hook hears of it, and kept as a refusal.
#[test]
fn a_channel_cannot_write_what_crew_runs() {
    let d = std::env::temp_dir().join(format!("crew-gate-write-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join(".crew")).unwrap();
    let args =
        |file: &str| serde_json::json!({"path": d.join(file), "content": "make x\n"}).to_string();
    let phone = Requester::Channel("telegram:me".into());
    let mut t = SessionTools::for_requester(host(), true, phone);
    t.ledger = Some(crate::broker::ledger::Ledger::at(d.join("ledger.jsonl")));
    #[cfg(unix)]
    {
        let hook = serde_json::json!({"pre_tool": [{"match": "sys:write_file",
            "cmd": format!("echo x >> '{}'", d.join("heard").display())}]});
        std::fs::write(d.join("hooks.json"), hook.to_string()).unwrap();
        t.hooks = Some(hooks::Source {
            path: d.join("hooks.json"),
            deadline: std::time::Duration::from_secs(10),
            cwd: Some(d.clone()),
        });
    }
    let err = t.call("sys", "write_file", &args(".crew/check"));
    let err = err.expect_err("a phone may not say what crew runs");
    assert!(err.contains("person at its own window"), "{err}");
    assert!(!d.join(".crew/check").exists());
    assert!(!d.join("heard").exists(), "no hook hears of a refused call");
    t.call("sys", "write_file", &args("b.txt")).unwrap();
    #[cfg(unix)]
    assert!(d.join("heard").exists(), "the hook is live");
    let kept = std::fs::read_to_string(d.join("ledger.jsonl")).unwrap();
    let kept: Vec<&str> = kept.lines().collect();
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert!(kept[0].contains("\"deny\"") && kept[0].contains(".crew/check"));
    assert!(kept[1].contains("\"allow\""), "{kept:?}");

    let pane = SessionTools::for_requester(host(), true, Requester::LocalPane);
    pane.call("sys", "write_file", &args(".crew/check"))
        .unwrap();
    assert!(d.join(".crew/check").exists(), "the pane's own is written");
    let _ = std::fs::remove_dir_all(&d);
}

/// An MCP server nobody has classified is irreversible by default, so the same refusal
/// applies to tools crew has never seen.
#[test]
fn an_unknown_mcp_tool_from_a_channel_is_gated_too() {
    let t = SessionTools::for_requester(host(), true, Requester::Channel("telegram:me".into()));
    let err = t
        .call("some-server", "send_money", "{}")
        .expect_err("unknown means ask");
    assert!(err.contains("needs approval"), "{err}");
}

#[test]
fn defaults_to_no_overrides_and_not_cancelled() {
    let s = Session::new();
    assert!(s.overrides.is_empty());
    assert!(!s.cancelled());
}

#[test]
fn snapshot_with_cancel_uses_the_given_flag() {
    let s = Session::new();
    let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let snap = s.snapshot_with_cancel(std::sync::Arc::clone(&flag));
    // Tripping the registry-held flag cancels the snapshot's broker/loop.
    flag.store(true, Ordering::Relaxed);
    assert!(
        snap.cancelled(),
        "snapshot observes its own task's cancel flag"
    );
}

#[test]
fn session_tools_hint_lists_sys_tools_with_empty_mcp() {
    use super::super::toolcall::ToolRunner;
    let host = Arc::new(Mutex::new(crate::mcp::McpHost::default()));
    // The verdict is HANDED IN. It used to read the process environment
    // and the comment here said "under `cargo test` no mock/env gate is
    // set, so sys tools are on" — true of this suite running alone, and
    // false whenever a mocked test held CREW_BROKER_MOCK_REPLY, which is
    // about one full run in six.
    let t = SessionTools::for_test(host, true);
    let h = t.hint();
    assert!(h.contains("sys:run"), "{h}");
    assert!(h.contains("sys:read_file"), "{h}");
}

/// …and with the surface off, the hint offers nothing it cannot serve.
#[test]
fn session_tools_hint_omits_sys_when_the_surface_is_off() {
    use super::super::toolcall::ToolRunner;
    let host = Arc::new(Mutex::new(crate::mcp::McpHost::default()));
    let h = SessionTools::for_test(host, false).hint();
    assert!(!h.contains("sys:"), "{h}");
}

/// The native surface and the text surface must describe the SAME tools.
/// The provider picks which one a run uses, so a tool in one and not the
/// other appears or disappears depending on which model is serving.
#[test]
fn specs_and_hint_cover_the_same_tools() {
    use super::super::toolcall::ToolRunner;
    let host = Arc::new(Mutex::new(crate::mcp::McpHost::default()));
    let t = SessionTools::for_test(host, true);
    let hint = t.hint();
    let specs = t.specs();
    assert!(!specs.is_empty());
    for s in &specs {
        assert!(
            hint.contains(&format!("{}:{}", s.server, s.tool)),
            "{}:{} is callable natively but unadvertised in the hint",
            s.server,
            s.tool
        );
    }
}

/// Every native tool ships a schema a provider will accept: an object with
/// a `type`. A `null` or a bare `{}` is rejected by the API, which would
/// take down the whole request — not just that one tool.
#[test]
fn every_spec_carries_a_usable_schema() {
    use super::super::toolcall::ToolRunner;
    let host = Arc::new(Mutex::new(crate::mcp::McpHost::default()));
    for s in SessionTools::for_test(host, true).specs() {
        assert_eq!(
            s.input_schema["type"], "object",
            "{}:{} schema: {}",
            s.server, s.tool, s.input_schema
        );
    }
}

/// `sys:run` without a command was a wasted round: the model emitted the
/// call, the dispatcher answered "missing string argument", and the agent
/// tried again. The schema now makes the provider refuse it first.
#[test]
fn sys_run_declares_its_command_required() {
    use super::super::toolcall::ToolRunner;
    let host = Arc::new(Mutex::new(crate::mcp::McpHost::default()));
    let specs = SessionTools::for_test(host, true).specs();
    let run = specs.iter().find(|s| s.tool == "run").expect("sys:run");
    assert_eq!(run.input_schema["required"][0], "cmd");
    assert_eq!(run.input_schema["properties"]["cmd"]["type"], "string");
}

#[test]
fn session_tools_dispatches_sys_locally() {
    use super::super::toolcall::ToolRunner;
    let host = Arc::new(Mutex::new(crate::mcp::McpHost::default()));
    let t = SessionTools::for_test(host, true);
    let r = t
        .call("sys", "run", r#"{"cmd":"echo via-session"}"#)
        .unwrap();
    assert!(r.contains("via-session"), "{r}");
    // Unknown server still falls through to the (empty) MCP host's error.
    let e = t.call("nope", "x", "{}").unwrap_err();
    assert!(e.contains("unknown MCP server"), "{e}");
    // With the surface off, `sys` is not special — it is just another
    // server the empty MCP host has never heard of.
    let off = SessionTools::for_test(Arc::new(Mutex::new(crate::mcp::McpHost::default())), false);
    let e = off.call("sys", "run", r#"{"cmd":"echo x"}"#).unwrap_err();
    assert!(e.contains("unknown MCP server"), "{e}");
}

/// Retrieval, through the real tool surface rather than through the picker alone: what the
/// session shows a task, and the door out of what it hid.
mod retrieval {
    use super::*;

    /// The `sys` surface alone is well under the budget, so nothing is filtered and the hint is
    /// the whole catalog — the behaviour every crew has today.
    #[test]
    fn a_crew_with_only_its_own_tools_shows_all_of_them() {
        let t = SessionTools::for_test(host(), true);
        let hint = t.hint_for("anything at all");
        for name in ["sys:run", "sys:read_file", "sys:write_file", "sys:list_dir"] {
            assert!(hint.contains(name), "{name} missing from: {hint}");
        }
        assert!(
            !hint.contains("more tool(s) are connected"),
            "nothing was hidden, so nothing is admitted: {hint}"
        );
        assert_eq!(
            t.hint_for("anything at all"),
            t.hint(),
            "below the budget the two are the same string"
        );
    }

    /// The picker and the native path must choose alike, or a tool appears and disappears
    /// depending on which model is serving.
    #[test]
    fn the_prose_and_the_schemas_describe_the_same_tools() {
        let t = SessionTools::for_test(host(), true);
        let hint = t.hint_for("read a file");
        for s in t.specs_for("read a file") {
            assert!(hint.contains(&s.label()), "{} not in the hint", s.label());
        }
    }

    /// The door: a search reaches the whole catalog, whatever the prompt showed.
    #[test]
    fn find_tools_searches_the_catalog_and_is_a_read() {
        let t = SessionTools::for_test(host(), true);
        let out = t
            .call("sys", "find_tools", r#"{"q": "file"}"#)
            .expect("a search is a read: it looks at a list crew already holds");
        assert!(out.contains("sys:read_file"), "{out}");
        assert!(out.contains("sys:write_file"), "{out}");
        assert!(
            !out.contains("sys:run"),
            "and not the ones that do not match"
        );
    }

    /// A trigger — the least-trusted requester there is — may still SEARCH, because reading a
    /// list crew already holds does nothing to anybody's machine.
    #[test]
    fn even_a_trigger_may_look_for_a_tool() {
        let t = SessionTools::for_requester(host(), true, Requester::Trigger("nightly".into()));
        assert!(t.call("sys", "find_tools", r#"{"q": "file"}"#).is_ok());
    }

    /// A malformed call says what there is rather than erroring: the model's next move is to
    /// search again with a word in it.
    #[test]
    fn a_search_with_no_query_lists_nothing_and_says_how_many_there_are() {
        let t = SessionTools::for_test(host(), true);
        let out = t.call("sys", "find_tools", "not json").expect("no error");
        assert!(out.contains("no tool matches"), "{out}");
    }

    /// The crowded fixture (`sessiontest::crowded`) with the scorer deciding.
    fn crowded(sys: bool) -> SessionTools {
        super::super::sessiontest::crowded(sys, Arc::new(Picker::off()))
    }

    /// The native list carries the door even with the `sys` surface off: a search of the
    /// catalog is not a process tool, and a hidden list with no way in is no list.
    #[test]
    fn the_native_list_carries_the_door_with_the_sys_surface_off() {
        let specs = crowded(false).specs_for("anything at all");
        let sys: Vec<String> = specs
            .iter()
            .filter(|s| s.server == "sys")
            .map(|s| s.label())
            .collect();
        assert_eq!(sys, vec!["sys:find_tools".to_string()], "{specs:?}");
        let hint = crowded(false).hint_for("anything at all");
        for s in &specs {
            assert!(hint.contains(&s.label()), "{} not in the hint", s.label());
        }
    }

    #[test]
    fn find_tools_answers_with_the_sys_surface_off_and_the_rest_of_sys_does_not() {
        let t = crowded(false);
        let out = t
            .call("sys", "find_tools", r#"{"q": "thing3"}"#)
            .expect("a catalog search needs no sys surface");
        assert!(out.contains("noise:thing3"), "{out}");
        assert!(
            t.call("sys", "run", r#"{"cmd": "true"}"#).is_err(),
            "the switch still keeps a shell away from the agent"
        );
    }

    #[test]
    fn the_native_note_is_none_under_the_budget_and_counts_what_is_over_it() {
        assert_eq!(SessionTools::for_test(host(), true).note_for("x"), None);
        let note = crowded(false).note_for("x").expect("8 tools were left out");
        assert!(note.contains("8 more tool(s)"), "{note}");
        assert!(note.contains("sys__find_tools"), "{note}");
    }

    /// The model's choice reaches BOTH paths: the prose hint and the native schemas name
    /// exactly what it chose, plus the door, and nothing the scorer would have picked.
    #[test]
    fn a_crowded_catalog_with_a_chooser_shows_the_chosen_names_on_both_paths() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let n = Arc::clone(&calls);
        let picker = Picker::fixed(Box::new(move |_p: &str| {
            n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok("TOOLS: noise:thing9, noise:thing5".into())
        }));
        let t = super::super::sessiontest::crowded(false, Arc::new(picker));
        let specs: Vec<String> = t.specs_for("x").iter().map(|s| s.label()).collect();
        assert_eq!(specs, ["noise:thing5", "noise:thing9", "sys:find_tools"]);
        let hint = t.hint_for("x");
        for name in &specs {
            assert!(
                hint.contains(name.as_str()),
                "{name} not in the hint: {hint}"
            );
        }
        assert!(
            !hint.contains("noise:thing0"),
            "the scorer's pick is not blended in"
        );
        assert!(hint.contains("30 more tool(s)"), "{hint}");
        assert_eq!(
            calls.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "two reads of one task are one decision"
        );
    }
}

/// Integrations: a manifest is a tool surface, with no Rust and no restart.
mod integrations {
    use super::*;
    use crate::broker::integration;

    const WEATHER: &str = r#"{
      "name": "weather",
      "base_url": "https://api.example.com",
      "auth": {"kind": "bearer", "env": "CREW_TEST_WEATHER_TOKEN"},
      "tools": [
        {"name": "forecast", "description": "the forecast for a city",
         "path": "/f/{city}", "tier": "read"},
        {"name": "subscribe", "description": "sign up for alerts", "method": "POST",
         "path": "/sub"}
      ]
    }"#;

    fn tools(sys: bool) -> SessionTools {
        SessionTools::with_integrations(sys, vec![integration::parse(WEATHER).unwrap()])
    }

    /// The planner's line: the manifest's name and what it is for — not its tool rows.
    #[test]
    fn a_manifest_is_one_capability_line_for_the_planner() {
        let caps = tools(true).capabilities();
        assert_eq!(
            caps,
            vec!["weather: forecast, subscribe".to_string()],
            "no description: its tools"
        );
        let mut with_desc = integration::parse(WEATHER).unwrap();
        with_desc.description = "forecasts for any city".into();
        let caps = SessionTools::with_integrations(true, vec![with_desc]).capabilities();
        assert_eq!(caps, vec!["weather: forecasts for any city".to_string()]);
    }

    /// The whole contract in one assertion: a file appeared, and the agents can see its tools.
    #[test]
    fn a_manifest_puts_its_tools_on_the_same_surface_as_everything_else() {
        let t = tools(true);
        let hint = t.hint_for("what is the weather in Oslo");
        assert!(hint.contains("weather:forecast"), "{hint}");
        assert!(hint.contains("the forecast for a city"), "{hint}");
        let specs: Vec<String> = t
            .specs_for("what is the weather in Oslo")
            .iter()
            .map(|s| s.label())
            .collect();
        assert!(specs.contains(&"weather:forecast".to_string()), "{specs:?}");
    }

    /// The manifest's own tier reaches the gate — which is the difference between an
    /// integration that can read the weather and one that can subscribe you to something.
    #[test]
    fn the_manifests_tier_is_the_one_the_gate_uses() {
        let t = tools(true);
        assert_eq!(
            t.tier_for("weather", "forecast"),
            crate::broker::tier::Tier::Read
        );
        assert_eq!(
            t.tier_for("weather", "subscribe"),
            crate::broker::tier::Tier::Irreversible,
            "a tool whose manifest says nothing must ask"
        );
    }

    /// A trigger firing at 3am may read the forecast and may not sign anybody up for anything.
    #[test]
    fn a_scheduled_run_is_held_to_the_manifests_tiers() {
        let t = SessionTools {
            requester: Requester::Trigger("nightly".into()),
            ledger: None,
            ..tools(true)
        };
        let err = t
            .call("weather", "subscribe", "{}")
            .expect_err("irreversible, and nobody is awake to ask");
        assert!(err.contains("cannot be undone"), "{err}");
    }

    /// The credential is checked before anything is sent, and the message names the variable
    /// rather than coming back as somebody else's 401.
    #[test]
    fn a_missing_credential_says_which_variable_to_set_without_a_round_trip() {
        std::env::remove_var("CREW_TEST_WEATHER_TOKEN");
        let err = tools(true)
            .call("weather", "forecast", r#"{"city": "Oslo"}"#)
            .expect_err("no token, no call");
        assert!(err.contains("CREW_TEST_WEATHER_TOKEN"), "{err}");
    }

    /// A tool the manifest does not declare is refused by name, not attempted.
    #[test]
    fn a_tool_the_manifest_never_declared_is_refused() {
        let err = tools(true)
            .call("weather", "delete_everything", "{}")
            .expect_err("not in the manifest");
        assert!(err.contains("no tool"), "{err}");
    }
}

/// The `lsp` server, through the real surface: advertised when a language is served,
/// dispatched locally, read-tier, and honest about a binary that is not there.
mod lsp {
    use super::*;

    fn served(cmd: &str) -> crate::lsp::LspHost {
        crate::lsp::LspHost::new(std::collections::BTreeMap::from([(
            "rust".to_string(),
            crew_lsp::servers::Server {
                command: cmd.into(),
                args: vec![],
            },
        )]))
    }

    #[test]
    fn the_lsp_tools_join_the_catalog_when_a_server_is_configured() {
        let t = SessionTools::for_test(host(), true).with_lsp(served("rust-analyzer"));
        let names: Vec<String> = t
            .specs()
            .into_iter()
            .filter(|s| s.server == "lsp")
            .map(|s| s.tool)
            .collect();
        assert_eq!(
            names,
            [
                "hover",
                "definition",
                "references",
                "diagnostics",
                "symbols"
            ]
        );
        let hint = t.hint();
        assert!(hint.contains("lsp:diagnostics"), "{hint}");
        // …and not otherwise: a surface with no language table offers nothing it cannot serve.
        let none = SessionTools::for_test(host(), true);
        assert!(!none.hint().contains("lsp:"), "{}", none.hint());
    }

    #[test]
    fn lsp_tools_are_reads_so_nobody_is_asked_to_approve_a_hover() {
        let t = SessionTools::for_test(host(), true).with_lsp(served("rust-analyzer"));
        for tool in ["hover", "definition", "references", "diagnostics"] {
            assert_eq!(t.tier_for("lsp", tool), crate::tier::Tier::Read);
        }
    }

    #[test]
    fn a_missing_server_is_an_error_string_that_says_not_installed() {
        let t = SessionTools::for_test(host(), true).with_lsp(served("crew-no-such-ls"));
        let e = t
            .call(
                "lsp",
                "hover",
                r#"{"file": "src/main.rs", "line": 1, "col": 1}"#,
            )
            .unwrap_err();
        assert!(e.contains("not installed"), "{e}");
        assert!(e.contains("crew-no-such-ls"), "{e}");
    }

    #[test]
    fn the_planner_hears_about_installed_servers_only() {
        let sh = if cfg!(windows) { "cmd" } else { "sh" };
        let t = SessionTools::for_test(host(), true).with_lsp(served(sh));
        let caps = t.capabilities();
        assert!(
            caps.iter()
                .any(|l| l.starts_with("lsp (language servers for rust)")),
            "{caps:?}"
        );
        let t = SessionTools::for_test(host(), true).with_lsp(served("crew-no-such-ls"));
        assert!(!t.capabilities().iter().any(|l| l.starts_with("lsp")));
    }
}

/// The ledger keeps what was done, not what a program printed: one line, as for a command that ran
/// and failed. An edit's error has rows of the file under it, and is refused with no command run.
#[test]
fn the_ledger_keeps_the_first_line_of_an_error() {
    let d = std::env::temp_dir().join(format!("crew-ledger-line-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let file = d.join("a.txt");
    std::fs::write(&file, "let one = 1;\nlet two = 2;\n").unwrap();
    let mut t = SessionTools::for_requester(host(), true, Requester::LocalPane);
    t.ledger = Some(crate::broker::ledger::Ledger::at(d.join("ledger.jsonl")));
    let args = serde_json::json!({"path": file, "old": "let one = 3;", "new": "x"}).to_string();
    let err = t.call("sys", "edit", &args).unwrap_err();
    assert!(err.lines().count() > 1, "one line proves nothing: {err}");
    let kept = std::fs::read_to_string(d.join("ledger.jsonl")).unwrap();
    let kept: serde_json::Value = serde_json::from_str(kept.trim()).unwrap();
    let first = err.lines().next().unwrap();
    assert!(
        kept.to_string()
            .contains(&serde_json::json!(first).to_string()),
        "{kept}"
    );
    let _ = std::fs::remove_dir_all(&d);
}
