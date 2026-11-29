use super::{ready, Facts, Ready, ISSUE_WAIT_MS};

fn facts() -> Facts {
    Facts {
        runnable: true,
        has_issue: false,
        sync_off: false,
        waited_ms: 0,
        project_busy: false,
    }
}

#[test]
fn a_row_waits_for_its_issue() {
    assert_eq!(ready(&facts()), Ready::Wait);
}

#[test]
fn an_issue_releases_it() {
    let f = Facts {
        has_issue: true,
        ..facts()
    };
    assert_eq!(ready(&f), Ready::Run);
}

#[test]
fn the_sync_being_off_releases_it_at_once() {
    let f = Facts {
        sync_off: true,
        ..facts()
    };
    assert_eq!(ready(&f), Ready::Run);
}

#[test]
fn the_wait_is_bounded() {
    let f = Facts {
        waited_ms: ISSUE_WAIT_MS - 1,
        ..facts()
    };
    assert_eq!(ready(&f), Ready::Wait);
    let f = Facts {
        waited_ms: ISSUE_WAIT_MS,
        ..facts()
    };
    assert_eq!(ready(&f), Ready::Run);
}

#[test]
fn a_busy_project_holds_even_a_ready_row() {
    let f = Facts {
        has_issue: true,
        sync_off: true,
        waited_ms: u64::MAX,
        project_busy: true,
        ..facts()
    };
    assert_eq!(ready(&f), Ready::Wait);
}

#[test]
fn a_deleted_or_done_row_is_dropped_whatever_else_is_true() {
    let f = Facts {
        runnable: false,
        has_issue: true,
        project_busy: true,
        ..facts()
    };
    assert_eq!(ready(&f), Ready::Drop);
}
