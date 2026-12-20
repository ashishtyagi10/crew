use serde_json::{json, Value};

use super::*;

/// The board as GraphQL gave it on rdactd, 2026-12-20, with the card's
/// column swapped for `at` (None: the card has no Status yet).
fn read(at: Option<&str>) -> Value {
    let now = at.map_or(Value::Null, |id| json!({"optionId": id}));
    json!({"data": {"repository": {"issue": {"projectItems": {"nodes": [{
        "id": "PVTI_1",
        "project": {"id": "PVT_1", "title": "RDACTD", "field": {
            "id": "PVTSSF_1",
            "options": [
                {"id": "f75ad846", "name": "Backlog"},
                {"id": "61e4505c", "name": "Ready"},
                {"id": "47fc9ee4", "name": "In progress"},
                {"id": "df73e18b", "name": "In review"},
                {"id": "98236657", "name": "Done"}]}},
        "fieldValueByName": now}]}}}}})
}

fn to(option: &str, column: &str) -> Move {
    Move {
        board: "RDACTD".into(),
        project: "PVT_1".into(),
        item: "PVTI_1".into(),
        field: "PVTSSF_1".into(),
        option: option.into(),
        column: column.into(),
    }
}

#[test]
fn a_card_in_an_earlier_column_or_none_moves_to_the_stage() {
    let review = || vec![to("df73e18b", "In review")];
    assert_eq!(pick(&read(Some("f75ad846")), Stage::InReview).0, review());
    assert_eq!(pick(&read(Some("47fc9ee4")), Stage::InReview).0, review());
    assert_eq!(pick(&read(None), Stage::InReview).0, review());
    let progress = vec![to("47fc9ee4", "In progress")];
    assert_eq!(
        pick(&read(Some("61e4505c")), Stage::InProgress),
        (progress, vec![])
    );
}

#[test]
fn a_card_there_or_further_along_stays() {
    for at in ["df73e18b", "98236657"] {
        assert_eq!(pick(&read(Some(at)), Stage::InReview), (vec![], vec![]));
    }
    assert_eq!(pick(&read(Some("df73e18b")), Stage::InProgress).0, vec![]);
    // A column the read did not list (renamed since): not crew's to move.
    assert_eq!(pick(&read(Some("gone")), Stage::InReview).0, vec![]);
}

fn project(v: &mut Value) -> &mut Value {
    &mut v["data"]["repository"]["issue"]["projectItems"]["nodes"][0]["project"]
}

fn options(v: &mut Value) -> &mut Vec<Value> {
    project(v)["field"]["options"].as_array_mut().unwrap()
}

#[test]
fn a_custom_column_to_the_right_is_a_persons_move() {
    let mut v = read(Some("aa"));
    options(&mut v).insert(4, json!({"id": "aa", "name": "QA"}));
    assert_eq!(pick(&v, Stage::InReview).0, vec![]);
    // The same column LEFT of In review is behind it: the card moves.
    let qa = options(&mut v).remove(4);
    options(&mut v).insert(1, qa);
    assert_eq!(pick(&v, Stage::InReview).0.len(), 1);
}

#[test]
fn a_board_without_the_column_or_a_status_field_is_named() {
    let mut v = read(None);
    options(&mut v).remove(3);
    assert_eq!(pick(&v, Stage::InReview), (vec![], vec!["RDACTD".into()]));
    project(&mut v)["field"] = Value::Null;
    assert_eq!(pick(&v, Stage::InProgress), (vec![], vec!["RDACTD".into()]));
    // "Done" reads as past review, but it is not the review column.
    assert!(!Stage::InReview.is_column("Done"));
    assert_eq!(pick(&json!({}), Stage::InReview), (vec![], vec![]));
}

#[test]
fn every_board_the_issue_is_on_moves() {
    let mut v = read(Some("f75ad846"));
    let nodes = v["data"]["repository"]["issue"]["projectItems"]["nodes"]
        .as_array_mut()
        .unwrap();
    let mut second = nodes[0].clone();
    second["id"] = json!("PVTI_2");
    nodes.push(second);
    let items: Vec<String> = pick(&v, Stage::InReview)
        .0
        .into_iter()
        .map(|m| m.item)
        .collect();
    assert_eq!(items, ["PVTI_1", "PVTI_2"]);
}

#[test]
fn a_board_the_token_cannot_see_is_skipped() {
    let mut v = read(None);
    *project(&mut v) = Value::Null;
    assert_eq!(pick(&v, Stage::InReview), (vec![], vec![]));
}
