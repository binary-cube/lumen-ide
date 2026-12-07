use super::*;

/// A mapped file made shorter by another program, read past its new end before its length
/// is looked at again: the gone pages read as zeros, the process goes on (without the guard,
/// the read stops it with `SIGBUS`); from then on it's read only up to the page mended, even
/// once the file grows back.
#[test]
fn a_read_past_a_truncated_file_s_end_reads_zeros() {
    let held = kernel::Scratch::new("fs-truncated-read");
    let path = held.join("emptied.log");
    std::fs::write(&path, "line\n".repeat(20_000)).unwrap();
    let mapped = crate::large::map(&path).unwrap();
    let bytes = mapped.bytes();
    assert_eq!(bytes.len(), 100_000);
    std::fs::OpenOptions::new().write(true).open(&path).unwrap().set_len(0).unwrap();
    // Read as the text was before the look: its last page, then its first.
    assert_eq!(std::hint::black_box(bytes[bytes.len() - 1]), 0);
    assert_eq!(std::hint::black_box(bytes[0]), 0);
    // Written again: never shown as the zeros mended in.
    std::fs::write(&path, "new\n".repeat(1000)).unwrap();
    kernel::eventually::Wait::up_to(std::time::Duration::from_millis(200))
        .holds("read only up to the page mended", || mapped.bytes().is_empty());
}

// A table of the test's own: the process's is the mapping tests' (never filled by this one).
static TABLE: Slots = slots();

/// A guard lets its slot go with it: as many mappings as the slots, then as many again.
#[test]
fn guards_give_their_slots_back() {
    let bytes = [1_u8; 8];
    for _ in 0..2 {
        let guards: Vec<Guard> = (0..SLOTS).map(|_| Guard::in_table(&TABLE, &bytes)).collect();
        assert!(guards.iter().all(|g| g.slot.is_some()), "a slot each");
        assert!(guarding(&TABLE, bytes.as_ptr() as usize).is_some());
        assert!(Guard::in_table(&TABLE, &bytes).slot.is_none(), "none left past them");
        drop(guards);
    }
    assert!(guarding(&TABLE, bytes.as_ptr() as usize).is_none(), "none held");
}
