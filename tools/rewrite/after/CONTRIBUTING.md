# Contributing

This is a personal tool that happens to be public. Issues and pull requests are welcome; so is reading the code and taking ideas out of
it. What follows is what you need to know to change something without breaking a device that already has the app installed.

## Start here

```bash
cd rust
cargo test -p neue-core
cargo run -p neue-app -- --scene ../fixtures/ui/builder
```

The first runs the rules, which need no screen. The second opens the app on made-up cards and keeps nothing. [`CLAUDE.md`](CLAUDE.md) is
the brief: where a thing goes, how it is tested, and what the tests hold. Each area has [a short page](docs/areas/) with how to add the
usual thing to it.

If you cannot build everything, push a branch: `rust.yml` builds and tests it on Linux, Windows and both kinds of Mac, and
`rust-android.yml` on a tablet and a phone.

## The rules that are not negotiable

- **A rule goes in `neue-core`, with a test.** If it can be said without mentioning the screen, it belongs there.
- **Every gesture has its key, its mouse and its finger**, in the tables of `neue-core/src/input/`.
- **What people have stored is read by every later version.** A stored field is only ever added, with a default
  ([storage](docs/areas/storage.md)).
- **Versions only rise**, and the names installed apps go by never change ([release](docs/areas/release.md)).
- **Made-up cards, decks and names only**, in tests, pictures and documents. No key, address or token.
- **Never build with `--features switched` to try something.** That is the app itself, and it opens your real data.

## Pull requests

- Say what you changed, and which tests you ran.
- An answer or a picture under `fixtures/` that changed is a behaviour that changed: say why.
- A change that reaches a device needs a release; a change to documents or tests does not. Say which one it is.
- Keep the diff to what the change needs.
