//! Not made yet: LINUX.md tells what it needs. It only has the shape of the Windows one, so that the rest builds.
use crate::{Desk, Event, Options, Waker};
use overlay_model::Trouble;

pub fn run<H: FnMut(Event, &mut dyn Desk)>(_options: Options, make: impl FnOnce(Waker) -> H) -> Result<(), Trouble> {
    let _handler = make(Waker::from_fn(|| {}));
    Err(Trouble::new("The overlay does not run on Linux yet"))
}

#[test]
fn says_so() { assert!(run(Options::new([crate::Target::claude()]), |_| |_: Event, _: &mut dyn Desk| {}).is_err()); }
