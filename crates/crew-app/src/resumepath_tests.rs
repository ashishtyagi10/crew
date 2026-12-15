use super::*;

fn unix() -> Host {
    Host {
        home: Some("/Users/me".into()),
        windows: false,
    }
}

fn win() -> Host {
    Host {
        home: Some("C:\\Users\\me".into()),
        windows: true,
    }
}

#[test]
fn inside_compares_whole_components() {
    let h = unix();
    assert!(h.inside("/a/b/c", "/a/b", true));
    assert!(h.inside("/a/b", "/a/b/", false));
    assert!(!h.inside("/a/b", "/a/b", true), "not the folder itself");
    assert!(!h.inside("/a/bc", "/a/b", false));
    assert!(!h.inside("/a/b/../c", "/a/b", false));
    assert!(!h.inside("/a/b/./c", "/a/b", false));
    assert!(!h.inside("a/b", "/a", false));
    assert!(!h.inside("/A/b", "/a", false), "case counts off Windows");
}

#[test]
fn windows_paths_ignore_case_and_slash_direction() {
    let h = win();
    assert!(h.inside("c:/Code/x", "C:\\code", true));
    assert!(h.inside("\\\\server\\share\\x", "//server/share", true));
    for not_absolute in ["\\x", "/x", "C:x"] {
        assert!(!h.absolute(not_absolute), "{not_absolute}");
    }
    assert_eq!(h.base("C:\\Tools\\Claude.EXE"), "claude");
    assert_eq!(unix().base("/bin/claude.exe"), "claude.exe");
}

#[test]
fn home_expands_only_as_a_whole_first_part() {
    let h = unix();
    assert_eq!(h.expand("~/code").as_deref(), Some("/Users/me/code"));
    assert_eq!(h.expand("~").as_deref(), Some("/Users/me"));
    assert_eq!(h.expand("~bob/code"), None);
    assert_eq!(h.expand("code"), None);
    assert_eq!(
        win().expand("~\\code").as_deref(),
        Some("C:\\Users\\me\\code")
    );
}
