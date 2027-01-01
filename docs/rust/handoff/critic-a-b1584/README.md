# The laws that read the sources (B1584)

`laws.patch` goes onto the line (`git am`), made over `451308db43`. Tests alone.

- **`rust/shipped.rs`**, one helper for every crate's tests (`#[path = "../../../shipped.rs"]`, so no crate depends on another for it). It takes
  a test's item out by itself, wherever it stands, and leaves the rest with its line numbers. Its own test, `sources_own` in neue-lanes, holds it over
  every source there is.
- **Who uses it**: neue-kit's, neue-net's and neue-operator's `law`; `rest_law`, `settings_places`, `log_law`, `none_law`, `duel_words`; and in
  neue-pages `ai_settings`, `builder_words`, `hurt`, `not_here_yet`, `seams`, `session_readers`, `world_page`.
- **Each was seen to fall** with a fault put after a `#[cfg(test)] mod tests;`.
- **What it found in shipped code**: one thing, and no fault. `foil.rs` names the classic foil's pink and cyan and the ink round a stamped name, below a
  test's function at line 133, and the kit's law had it down for lines and gradients alone. Its own comment there already says "colour that is the
  card's own". The list says so now.
- Time: the operator's law takes 25 s here where it took 14; the others are as they were.

**On the joined tree**: `laws-on-8a6c809e28.patch` is the same, laid on `8a6c809e28` (`git am`). `duel_words.rs` is not there any more; `owner_words` and
`journal_law` cut a file off in the same way and read whole now. 17 files of tests, each run there; clippy clean of neue-lanes, neue-kit, neue-net and neue-operator.
