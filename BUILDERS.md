# Working in this repository

This repository is one app of Sankasi OS: complete source, nothing else needed. No secret is needed anywhere and none may be written into the tree,
a commit, a log or the workflow.

1. **Change.** The app is under `apps/` and `crates/`; the shared libraries are in `third_party/` and may be edited too. Keep the rules: our
   name only (`Writer`), no upstream name, link, account, updater or reporting service, no network call to a third party, menus in the Sankasi
   top bar, one title bar (the system frame).
2. **Build and test.** For the crate you changed: `cargo test --release -p <crate>`; the whole app: `cargo build --release -p wordcraft`. The full
   test run and the package are built on GitHub.
3. **Commit.** One commit per change, a short message that says what and why, author `Sankasi <noreply@sankasi.com>`. History only grows: no
   force-push, no rewriting. Changes under `.github/`, `packaging/` and `rust-toolchain.txt` change the build itself and
   need the maintainer's review first. The branch `vendor` is for taking in upstream changes (`tools/regenerate.sh`), not for daily work.
4. **The package.** Every push to `main` starts the workflow `build` (tests, `.deb`). The `.deb` is the run's artifact `deb`; its
   version is `<version>~git.<commit>` and names the commit it was built from. A red run needs a look first.
5. **Before calling a change done:** install the `.deb`, run the whole journey (open, use every button and menu, type, save, close, reopen), look at
   the pictures, and run the Sankasi check-clean gate on it (`tools/craft/check-clean.sh` of the Sankasi OS source; the maintainers also run it on every package before it ships).
