use super::*;

/// Arguments are counted at the top level of a signature: generics, closures' types and
/// `self` don't count as more.
#[test]
fn arguments_are_counted_as_written() {
    let code = "
        fn none() {}
        pub fn three(a: u8, b: HashMap<K, V>, c: impl Fn(u8, u8) -> u8) -> u8 { 0 }
        fn methods(&mut self, a: u8, b: u8, c: u8, d: u8) {}
        fn generic<T: Into<String>, U>(a: T, b: U, c: (u8, u8), d: [u8; 2]) {}
        fn lifetimes<'a>(&'a self, a: &'a str) {}
        let myfn = 1;
    ";
    assert_eq!(arities(code), [0, 3, 4, 4, 1]);
}

/// Over the limit: refused when new, or one more in a file; one fewer asks the list to
/// follow; as listed, nothing.
#[test]
fn a_long_signature_is_refused_unless_listed() {
    let long = Source {
        path: "modules/a/b/src/x.rs".into(),
        text: "fn f(a: u8, b: u8, c: u8, d: u8) {}".into(),
    };
    assert_eq!(violations(std::slice::from_ref(&long), &BTreeMap::new()).len(), 1, "new");
    let listed = read_listed("# before\nmodules/a/b/src/x.rs 1\n");
    assert!(violations(std::slice::from_ref(&long), &listed).is_empty());
    let more = read_listed("modules/a/b/src/x.rs 2\n");
    assert!(violations(&[long], &more)[0].contains("write 1"));
    let test = Source {
        path: "modules/a/b/tests/unit/x.rs".into(),
        text: "fn f(a: u8, b: u8, c: u8, d: u8) {}".into(),
    };
    assert!(violations(&[test], &BTreeMap::new()).is_empty(), "tests aren't looked at");
}

/// A signature fixed from outside, marked above it (or above its `extern` block), isn't
/// counted; the mark covers only what follows it.
#[test]
fn a_foreign_signature_marked_is_left_out() {
    let text = "
        // a foreign signature: the system's window procedure.
        #[allow(unused)]
        unsafe extern \"system\" fn proc(a: u8, b: u8, c: u8, d: u8) -> u8 { 0 }
        fn ours(a: u8, b: u8, c: u8, d: u8) {}
        // a foreign signature: declared as the C library has them.
        unsafe extern \"C\" {
            fn one(a: u8, b: u8, c: u8, d: u8);
            fn two(a: u8, b: u8, c: u8, d: u8, e: u8);
        }
        fn after(a: u8, b: u8, c: u8, d: u8) {}
    ";
    assert_eq!(arities(&code(text)), [4, 4]);
}
