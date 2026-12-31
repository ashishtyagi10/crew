//! The same file under other names: through a link, behind one, by a folder's second name.
#![cfg(unix)]
use super::*;

#[test]
fn a_link_is_judged_by_where_it_leads() {
    use std::os::unix::fs::symlink;
    let f = Fix::new("link");
    let proj = f.0.join("home/proj");
    std::fs::create_dir_all(proj.join(".crew")).unwrap();
    std::fs::write(proj.join("src/a.rs"), "").unwrap();
    // To a file that is not there yet: writing the link makes it.
    symlink(".crew/check", proj.join("n")).unwrap();
    symlink(".crew", proj.join("d")).unwrap();
    symlink("src/a.rs", proj.join("ok")).unwrap();
    let bad = ["n", "d/check", "d/new/x", "gone/../n"];
    assert_eq!(f.refused("home/proj", &bad), bad);
    assert_eq!(f.refused("home/proj", &["ok"]), [""; 0]);
}

/// Dotfiles kept in a folder of their own, and a check that is a link to a script: the file behind
/// the link is what runs, and the link's own name says so too.
#[test]
fn the_file_behind_a_startup_link_is_refused_by_either_name() {
    use std::os::unix::fs::symlink;
    let f = Fix::new("behind");
    let (home, proj) = (f.0.join("home"), f.0.join("home/proj"));
    for d in ["home/dotfiles/fish", "home/proj/.crew", "home/proj/scripts"] {
        std::fs::create_dir_all(f.0.join(d)).unwrap();
    }
    for file in [
        "home/dotfiles/zshrc",
        "home/dotfiles/hooks",
        "home/proj/scripts/check",
    ] {
        std::fs::write(f.0.join(file), "").unwrap();
    }
    symlink(home.join("dotfiles/zshrc"), home.join(".zshrc")).unwrap();
    symlink(home.join("dotfiles/fish"), home.join(".fish")).unwrap();
    symlink(
        home.join("dotfiles/hooks"),
        home.join("conf/crew/hooks.json"),
    )
    .unwrap();
    symlink("../scripts/check", proj.join(".crew/check")).unwrap();
    // Two levels down, only the link's own name tells.
    std::fs::create_dir_all(home.join(".config/x")).unwrap();
    symlink(home.join("dotfiles/README"), home.join(".config/x/rc")).unwrap();
    std::fs::write(home.join("dotfiles/README"), "").unwrap();
    // One that leads to home, or above it, must not refuse all that is there.
    symlink(&home, home.join(".me")).unwrap();
    symlink(&f.0, home.join(".up")).unwrap();
    let bad = [
        "H/.zshrc",
        "H/dotfiles/zshrc",
        "H/dotfiles/fish/new.fish",
        "H/dotfiles/hooks",
        "H/.config/x/rc",
        ".crew/check",
        "scripts/check",
    ];
    assert_eq!(f.refused("home/proj", &bad), bad);
    let fine = ["H/dotfiles/README", "scripts/other", "b.txt"];
    assert_eq!(f.refused("home/proj", &fine), [""; 0]);
}

/// A Mac shows the same folder under a second name, which `canonicalize` leaves as it is.
#[cfg(target_os = "macos")]
#[test]
fn a_folder_by_its_second_name_is_the_same_folder() {
    let f = Fix::new("firm");
    let real = f.0.canonicalize().unwrap();
    let twin = Path::new("/System/Volumes/Data").join(real.strip_prefix("/").unwrap());
    if !twin.is_dir() {
        return;
    }
    let at = f.at("home/proj");
    assert!(at.trusted(&twin.join("home/.zshrc")));
    assert!(at.trusted(&twin.join("home/conf/crew/hooks.json")));
    assert!(!at.trusted(&twin.join("home/notes/x.md")));
}
