# The kit and its look

Paths are under `rust/crates/`. The look's rules at length: `docs/neue-ui/NEUE-UI.md`.

**What it does.** Everything the app says is words on paper: Instrument Sans in regular and medium, in Title, Body and Label. A choice made
is medium, a choice not made is quiet. There are no boxes, lines, icons or colours to press. `neue-kit` lays a tree of nodes out in whole
pixels and paints it with Skia.

## The files that matter

| File | What |
| --- | --- |
| `neue-kit/src/kit.rs` | The controls: `words`, `label`, `title`, `action`, `toggle`, `choice_row`, `field`, `menu_row`, `count`, `notice` |
| `neue-kit/src/layout.rs` | `Node`: `row`, `column`, `flow`, `stack`, weights, paddings, scrolls |
| `neue-kit/src/press.rs` | What can be pressed: its name, its caption, why it is off |
| `neue-kit/src/reader.rs` | What a screen reader is told, read off the same tree |
| `neue-kit/src/tokens.rs` | The three looks' colours, type and times, from `fixtures/ui/tokens.json` |
| `neue-kit/tests/law.rs` | The look's law, and the files that draw content |
| `neue-kit/src/part.rs`, `neue-pages/src/above.rs` | A page painted again only where it changed; what stands over the page |
| `neue-pages/src/shell/aloud.rs` | What is said to a screen reader that nobody has their keys on |

## Use it

```rust
let save = kit.action("Save", ActionStyle::default()).pressing(Press::new("prep:save"));
let row = Node::row(kit.px(12.0), Bias::CENTER, vec![kit.words("Lantern Parade", true, false), save]);
```

- `kit.px(12.0)` is 12 dp in this window's pixels. A bare number is pixels, and wrong on every other screen.
- A press's name starts with the page's own word (`prep:`). `shell:` and `menu:` are the window's; `scroll:…` scrolls by itself.
- **What is off says why**: `Press::new(name).unless(nothing_to_save, Some("Nothing to save"))`. A control that shows no words needs a label
  (`Press::labelled(name, "Use it at the table")`), which is its caption and its name for a screen reader.
- **An action has room round its word**, so in a column it stands further in than the words over it. `Node::row(0, Bias::START, vec![action]).with(kit.flush_start())`
  puts its first letter under theirs.
- Colours come from `kit`'s tokens by what they are for. A lane or a picture test cannot tell you that a colour is wrong in High contrast:
  look.

## Add a control

Only when words, an action, a choice, a toggle and a field cannot say it. It is a function in `kit.rs` that returns a `Node`, stands on the
kit's own page (`kit_page.rs`), and has its state told to a screen reader.

## Draw something that has colour

Cards, charts, slides, boards and faces are content. They are drawn in a file named for what it draws, listed in `NAMED` in
`neue-kit/tests/law.rs` with exactly the laws it breaks and a sentence of why. A law listed and no longer broken fails too. Never add a page
or a dialog to that list: move the drawing out into a file of its own.

## Draw something yourself

A node that draws takes a `Painter` (`layout.rs`), and a page that stands as it was laid out is painted again only where something says that it changed. So
which kind you make matters:

| Made by | When |
| --- | --- |
| `Painter::made(value, draws)` | It draws from `value` alone. The best one: a page laid out again with the same value is not painted there again |
| `Painter::tells(says, draws)` | It looks something up as it draws (a clock, a light, a cache): `says` answers that, and `draws` is given the answer |
| `Painter::made_telling(value, says, draws)` | Both: it draws from `value`, and looks up what `says` tells |
| `Painter::still(draws)` | It draws only from what it closed over. The file is read for that and named in `STILL` in `tests/law.rs` |
| `Painter::unknown(draws)` | You are not sure. Right, and the whole page is painted at every frame |

**One stale point is a fault, a frame painted whole is not.** A painter that looks something up and does not tell of it leaves the old picture standing.
`cargo test -p neue-pages --test partly` holds a page painted in part to the page painted whole; its long half, four minutes, is
`cargo test --release -p neue-pages --test partly -- --ignored long`. Why no clip will do: `docs/rust/handoff/painted-in-part.md`.

## Say it to whoever listens

A screen reader has the words of what the keys are on by itself. Where those are not enough, `Press::told(name)` is what it is called for the ear alone:
one of several that say the same word, or a card in the middle of a sentence. What happens where nobody's keys are (an answer that landed, a move of the
other player, a card added) is said by `app.says(words)`, which does nothing while nobody listens. `--test by_keys` does the app's whole work by the
keyboard and what is said, with no picture; `tools/ear/` has a real screen reader read the real program.

## What breaks when done wrong

- **A row that fits a desk is cut on a phone.** 360 dp is a real width, and text may be 1.3 times larger. Use `Node::flow`, or give one
  child the weight. `--test large_letters` and `--test text_size` hold the known places; look at yours.
- **Something loops**: a frame asked for on every frame costs the person's battery all night. Move by `neue-pages/src/motion.rs`, which stops
  when it has arrived; motion that never arrives asks `shell/ambient.rs` first.
- **A shadow, a radius or a tint to make something stand out**: weight and space do that here.

Its tests: `neue-kit --test law --test kit_page --test reader`; `neue-pages --test screen_reader --test every_press --test by_keys --test partly`.
