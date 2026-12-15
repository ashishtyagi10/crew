use super::*;

fn h() -> Host {
    Host {
        home: None,
        windows: false,
    }
}

#[test]
fn uuid_is_five_hex_groups() {
    assert!(fits(
        &Matcher::Uuid,
        "015d3962-6f9e-45c3-92bc-c7cef5068215",
        &h()
    ));
    assert!(fits(
        &Matcher::Uuid,
        "015D3962-6F9E-45C3-92BC-C7CEF5068215",
        &h()
    ));
    for bad in [
        "015d3962-6f9e-45c3-92bc-c7cef506821",
        "015d3962-6f9e-45c3-92bc-c7cef50682150",
        "015d3962x6f9e-45c3-92bc-c7cef5068215",
        "g15d3962-6f9e-45c3-92bc-c7cef5068215",
        "015d3962-6f9e-45c3-92bc-c7cef5068215-",
        "",
    ] {
        assert!(!fits(&Matcher::Uuid, bad, &h()), "{bad}");
    }
}

#[test]
fn id_and_name_keep_to_their_letters() {
    assert!(fits(&Matcher::Id, &"a".repeat(128), &h()));
    assert!(!fits(&Matcher::Id, &"a".repeat(129), &h()));
    assert!(!fits(&Matcher::Id, "", &h()));
    assert!(!fits(&Matcher::Id, "a-b", &h()));
    for ok in ["my-proj", "1234.tty.host", "deploy/web"] {
        assert!(fits(&Matcher::Name, ok, &h()), "{ok}");
    }
    for bad in ["-x", ".x", "/x", "a//b", "a/../b", "a b", "a;b", ""] {
        assert!(!fits(&Matcher::Name, bad, &h()), "{bad}");
    }
}

#[test]
fn a_literal_list_is_any_one_word_exactly() {
    let m = Matcher::Lit(vec!["--resume".into(), "-r".into()]);
    assert!(fits(&m, "-r", &h()) && fits(&m, "--resume", &h()));
    assert!(!fits(&m, "--resume=x", &h()) && !fits(&m, "-R", &h()));
}
