use super::*;

#[test]
fn a_name_is_safe_on_every_disk() {
    assert_eq!(file_name("../../etc/passwd", "file"), "passwd");
    assert_eq!(file_name(r"C:\Users\x\photo.png", "file"), "photo.png");
    assert_eq!(file_name("a:b*c?.txt", "file"), "a-b-c-.txt");
    assert_eq!(file_name("...hidden", "file"), "hidden");
    assert_eq!(file_name("CON.txt", "file"), "_CON.txt");
    assert_eq!(file_name(" \n ", "file"), "file");
    let long = format!("{}.png", "x".repeat(300));
    let cut = file_name(&long, "file");
    assert_eq!(cut.chars().count(), MAX_NAME);
    assert!(cut.ends_with(".png"));
}

#[test]
fn a_page_ends_in_md() {
    assert_eq!(page_name("Meeting notes", "page"), "Meeting notes.md");
    assert_eq!(page_name("todo.MD", "page"), "todo.MD");
    assert!(is_page("index.md"));
    assert!(!is_page("../index.md"));
    assert!(!is_page("photo.png"));
}

#[test]
fn a_taken_name_gets_a_number() {
    let taken = ["photo.png", "photo (2).png", "notes"];
    let is_taken = |n: &str| taken.contains(&n);
    assert_eq!(unique("photo.png", is_taken), "photo (3).png");
    assert_eq!(unique("notes", is_taken), "notes (2)");
    assert_eq!(unique("free.md", is_taken), "free.md");
}

#[test]
fn images_are_known_by_their_extension() {
    assert!(is_image("a.PNG"));
    assert!(!is_image("a.pdf"));
}
