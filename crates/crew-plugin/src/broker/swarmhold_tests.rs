//! The swarm never sees `sys:decide`: the relay alone reads the note.
use super::*;

/// A surface offering `sys:decide` beside `sys:todo`, as the session's does.
struct Both;

fn spec(tool: &str) -> ToolSpec {
    ToolSpec {
        server: "sys".into(),
        tool: tool.into(),
        description: "d".into(),
        input_schema: serde_json::json!({"type": "object"}),
    }
}

impl Tools for Both {
    fn hint(&self) -> String {
        "TOOLS:\n- sys:todo \u{2014} x\n- sys:decide \u{2014} y".into()
    }
    fn call(&self, _s: &str, tool: &str, _a: &str) -> Result<String, String> {
        Ok(format!("ran {tool}"))
    }
    fn specs(&self) -> Vec<ToolSpec> {
        vec![spec("todo"), spec("decide")]
    }
}

#[test]
fn the_swarm_surface_lacks_decide_everywhere_it_could_be_found() {
    let t = withhold(Arc::new(Both));
    assert!(t.hint().contains("sys:todo") && !t.hint().contains("decide"));
    assert!(!t.hint_for("x").contains("decide"));
    for s in [t.specs(), t.specs_for("x")] {
        let names: Vec<_> = s.iter().map(|s| s.tool.as_str()).collect();
        assert_eq!(names, ["todo"]);
    }
    let said = t.call("sys", "decide", "{\"text\": \"x\"}").unwrap_err();
    assert!(said.contains("not offered"), "{said}");
    assert_eq!(t.call("sys", "todo", "{}").unwrap(), "ran todo");
}

#[test]
fn the_real_session_surface_has_it_and_the_swarms_does_not() {
    let session = crate::broker::session::Session::new();
    assert!(session
        .tools_with_sys(true)
        .unwrap()
        .specs()
        .iter()
        .any(|s| s.tool == "decide"));
    let swarm = super::super::tools_with_sys(&session, true).unwrap();
    assert!(!swarm.specs().iter().any(|s| s.tool == "decide"));
    assert!(!swarm.hint().contains("sys:decide"));
    assert!(swarm.specs().iter().any(|s| s.tool == "todo"));
}
