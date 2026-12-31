use super::Marks;

#[test]
fn marks_keep_their_order_cost_nothing_empty_and_stop_at_the_cap() {
    assert!(Marks::default().is_empty());
    let m = Marks::of(['\u{94d}', '\u{200d}']);
    assert!(!m.is_empty());
    assert_eq!(m.chars().collect::<String>(), "\u{94d}\u{200d}");
    let mut full = Marks::of(['\u{301}'; Marks::CAP]);
    assert!(!full.push('\u{305}'), "a mark past the cap is dropped");
    assert_eq!(full.chars().count(), Marks::CAP);
    let mut m = Marks::default();
    assert!(!m.push('\0'), "NUL is the empty slot, never a mark");
    assert!(m.is_empty());
}

/// The longest emoji on Unicode's recommended list, whole.
#[test]
fn the_longest_emoji_fits() {
    let kiss =
        "\u{1f469}\u{1f3fd}\u{200d}\u{2764}\u{fe0f}\u{200d}\u{1f48b}\u{200d}\u{1f468}\u{1f3fd}";
    let m = Marks::of(kiss.chars().skip(1));
    assert_eq!(m.chars().count(), kiss.chars().count() - 1);
}

#[test]
fn only_a_cell_with_marks_is_wider_than_its_character() {
    assert!(Marks::of(['\u{fe0f}']).wide(true).is_wide());
    assert!(!Marks::of(['\u{fe0f}']).wide(false).is_wide());
    assert!(!Marks::default().wide(true).is_wide());
}
