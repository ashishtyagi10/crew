use super::*;
use crate::hookagent::Agent::{Claude, Codex};

#[test]
fn the_owner_is_the_nearest_claude_never_the_parent_shell() {
    // hook <- sh 30 <- claude 20 <- bash 10 <- crew 5
    let table = |pid| match pid {
        30 => Some(("sh".to_string(), Some(20))),
        20 => Some(("claude".to_string(), Some(10))),
        10 => Some(("bash".to_string(), Some(5))),
        5 => Some(("crew".to_string(), Some(1))),
        _ => None,
    };
    assert_eq!(owner_above(30, Claude, table), Some(20));
    assert_eq!(owner_above(10, Claude, table), None, "no claude above bash");
    let node = |pid| match pid {
        30 => Some(("sh".to_string(), Some(20))),
        20 => Some(("node".to_string(), Some(1))),
        _ => None,
    };
    assert_eq!(owner_above(30, Claude, node), None);
    assert_eq!(owner_above(1, Claude, table), None);
}

#[test]
fn a_codex_hook_finds_codex_not_a_claude_above_it() {
    // hook <- sh 30 <- codex 20 <- node 15 <- claude 10
    let table = |pid| match pid {
        30 => Some(("sh".to_string(), Some(20))),
        20 => Some(("codex".to_string(), Some(15))),
        15 => Some(("node".to_string(), Some(10))),
        10 => Some(("claude".to_string(), Some(1))),
        _ => None,
    };
    assert_eq!(owner_above(30, Codex, table), Some(20));
    assert_eq!(owner_above(30, Claude, table), Some(10));
    assert_eq!(owner_above(15, Codex, table), None);
}
