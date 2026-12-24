use super::*;

struct Sizes(u32);
struct Command(&'static str);

#[test]
fn the_first_type_that_matches_runs_and_only_it() {
    let mut seen = Vec::new();
    let data = Command("refresh");
    let taken = Given::of(&data)
        .on(|Sizes(n): &Sizes| seen.push(format!("sizes {n}")))
        .on(|Command(id): &Command| seen.push(format!("command {id}")))
        .on(|_: &Command| seen.push("again".into()))
        .taken();
    assert!(taken);
    assert_eq!(seen, ["command refresh"]);
}

#[test]
fn a_type_none_takes_is_said() {
    assert!(!Given::of(&1_u8).on(|_: &Sizes| {}).taken());
}
