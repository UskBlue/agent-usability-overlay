Not the overlay itself: that is in `../../rust`.

Versions up to 24 were written in C#. They look here for a newer version, and run `build.ps1` to get it. That now fetches the finished Rust program, so those versions move over by themselves. `rust/crates/setup/release/publish.ps1` fills in both files.
