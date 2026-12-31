---
id: 0001
status: todo
rank: 10
---

# Mark ek as deprecated on crates.io

Asked by the human on 2026-12-31, to be done as soon as possible. ek moved to
Blood in 0.0.7, and crates.io stops at 0.0.6, the last version in Rust.

crates.io has no "deprecated" switch (checked on 2026-12-31), and a crate's
page only changes with a new version. So the notice is one last crate version:

- a `description` that starts with "DEPRECATED", which the page and the search
  results show, and a README that says where ek lives now;
- a small program that prints the same notice, so `cargo install ek` explains
  itself instead of installing an old ek.

Do not yank the old versions: yanking gives no reason, and it breaks builds of
the 0.0.4 to 0.0.6 proxy image, which install the crate.

Publishing cannot be undone and needs the `CARGO_REGISTRY_TOKEN` secret, so
the human approves the text and the version number first.

Done when https://crates.io/crates/ek shows the notice and `cargo install ek`
prints it.
