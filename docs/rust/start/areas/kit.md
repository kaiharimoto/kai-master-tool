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

## Use it

```rust
let save = kit.action("Save", ActionStyle::default()).pressing(Press::new("prep:save"));
let row = Node::row(kit.px(12.0), Bias::CENTER, vec![kit.words("Lantern Parade", true, false), save]);
```

- `kit.px(12.0)` is 12 dp in this window's pixels. A bare number is pixels, and wrong on every other screen.
- A press's name starts with the page's own word (`prep:`). `shell:` and `menu:` are the window's; `scroll:…` scrolls by itself.
- **What is off says why**: `Press::new(name).unless(nothing_to_save, Some("Nothing to save"))`. A control that shows no words needs a label
  (`Press::labelled(name, "Use it at the table")`), which is its caption and its name for a screen reader.
- Colours come from `kit`'s tokens by what they are for. A lane or a picture test cannot tell you that a colour is wrong in High contrast:
  look.

## Add a control

Only when words, an action, a choice, a toggle and a field cannot say it. It is a function in `kit.rs` that returns a `Node`, stands on the
kit's own page (`kit_page.rs`), and has its state told to a screen reader.

## Draw something that has colour

Cards, charts, slides, boards and faces are content. They are drawn in a file named for what it draws, listed in `NAMED` in
`neue-kit/tests/law.rs` with exactly the laws it breaks and a sentence of why. A law listed and no longer broken fails too. Never add a page
or a dialog to that list: move the drawing out into a file of its own.

## What breaks when done wrong

- **A row that fits a desk is cut on a phone.** 360 dp is a real width, and text may be 1.3 times larger. Use `Node::flow`, or give one
  child the weight. `--test large_letters` and `--test text_size` hold the known places; look at yours.
- **Something loops**: a frame asked for on every frame costs the person's battery all night. Move by `neue-pages/src/motion.rs`, which stops
  when it has arrived; motion that never arrives asks `shell/ambient.rs` first.
- **A shadow, a radius or a tint to make something stand out**: weight and space do that here.

Its tests: `neue-kit --test law --test kit_page --test reader`; `neue-pages --test screen_reader --test every_press`.
