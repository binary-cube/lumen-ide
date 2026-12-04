//! A kind declared as checked (`extensions::checked!`): every loaded contribution of it is
//! checked by the one check of everything, what's wrong said.

use extensions::{Checked, Loaded, all_checked};

#[derive(Debug, Clone)]
struct Sample(bool);

impl Checked for Sample {
    fn check(&self) -> Result<(), String> {
        if self.0 { Ok(()) } else { Err("sample: wrong".into()) }
    }
}

extensions::checked!(Sample);

#[test]
fn every_checked_contribution_is_checked() {
    let mut loaded = Loaded::default();
    loaded.keep(vec![Sample(true), Sample(false)]);
    let (wrong, kinds) = all_checked(&loaded);
    assert!(kinds >= 1);
    assert_eq!(wrong, ["sample: wrong"]);
}
