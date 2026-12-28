# Writer for Sankasi OS

Writer (`sankasi-writer`) is an application of Sankasi OS. The source is here, complete: the application, the shared libraries it
needs (`third_party/`), and the packaging. Build and test with plain `cargo`; there is nothing to download besides the crates.io
dependencies and the Rust toolchain named in `rust-toolchain.txt`.

    cargo test --release --workspace
    bash packaging/build-deb.sh dist        # -> dist/sankasi-writer_<version>~git.<commit>_amd64.deb

Every push to `main` builds the package on GitHub Actions (`.github/workflows/build.yml`); the `.deb` is the build's artifact.

## Where it comes from

See `NOTICE` for the origin of this program. Licence: `LICENSE-MIT` and `LICENSE-APACHE` (MIT OR Apache-2.0);
`ATTRIBUTION.md` and `third_party/*/ATTRIBUTION.md` list the third-party material. `UPSTREAM` holds the commit this tree was made from.

## Changes by Sankasi

- the menu is the Sankasi top bar's (`third_party/craft-libs/crates/menu/src/sankasi.rs`), the window has the system frame
- no account, sign-in, updater, usage reporting or cloud service: the network clients of the shared libraries are removed
  (every package is checked for it by the maintainers before it ships)
- name, icon and desktop files are Sankasi's

Updates reach users through the Sankasi software sources only.

## Taking in upstream changes

`tools/regenerate.sh` rebuilds the tree from a newer upstream commit and commits it on the branch `vendor`; then
`git merge vendor` brings it into `main` (conflicts appear only where we edited the same lines).
