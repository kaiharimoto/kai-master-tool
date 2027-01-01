# The guide's book: its writer, its reader and its exports

Paths are under `rust/crates/`. The format: `docs/guide/FORMAT.md`; how it is written: `docs/guide/STYLE.md`.

**What it does.** Each deck may have a book: chapters, sections and blocks (words, tables, lines of play, odds, charts). Ai writes it a
chapter at a time, checked by code. The person reads it in the app, edits its words, marks it up and hands it on as a PDF, a page or
slides.

## The files that matter

Under `neue-core/src/ai/report/book/`, but for the last two.

| File | What |
| --- | --- |
| `guide_book.rs` | The book and every kind of block. A kind it does not know is kept as it was (`Block::Unknown`) |
| `book_writer.rs`, `book_checks.rs`, `reader_guide_tool.rs` | How Ai writes, and what is refused |
| `guide_facts.rs`, `lookups.rs` | The numbers, worked out from the deck and never by Ai |
| `book_flow/` | **The layout, made once**: every block as drawings on a grid |
| `pdf_ink.rs`, `svg_ink.rs` | Two painters of those drawings. The third is `neue-pages/src/reader/drawing.rs` |
| `guide_reading_html.rs` | The other page: words that flow, for a guide with a home of its own |
| `book_notes.rs`, `book_suggestions.rs`, `guide_review.rs` | What the person keeps beside a book |
| `chapter_past.rs` | A chapter as it was before Ai wrote over it: a few of each, on this device alone. The person puts one back in `neue-pages/src/reader/earlier.rs` |
| `own_words.rs`, `own_kept.rs` | Which words are the person's own (`<deck>.own.json`, a print of each), and what Ai writes over them, held until they say yes (`neue-pages/src/tray/guide_words.rs`) |
| `read_back.rs` | The whole guide read by code before a swarm that wrote on it is done: a list for the swarm to answer |
| `guide_aloud.rs`, and `neue-pages/src/reader/aloud.rs` | The guide as a screen reader is told it, off the page that flows |
| `neue-pages/src/reader/` | The reader |
| `neue-pages/src/tools/guide.rs` | `reader_guide`, Ai's one way in |

## Add a kind of block

1. `guide_book.rs`: its class and its line in `blocks!`, with its stored name. **A new kind, never a new field on an old one**: an older app
   keeps an unknown block, and an app up to 2.0.0 loses an unknown field when Ai next writes. Since then `guide_over.rs` keeps it: write a whole book
   over one that stands through it, never with `guide_book::write`.
2. `book_checks.rs`: what makes it wrong or thin. Its words with numbers in them join `number_texts`, so that each is held to a proof.
3. `book_flow/`: how it is laid out on a page and in the scroll's three widths. The PDF, the page and the reader draw it from there.
4. `guide_reading_html.rs`: the same in flowing words. A screen reader hears the block from there, so it needs nothing of its own.
5. `neue-pages/src/reader/`: `editing.rs` for what of it can be typed over, `item.rs` if it is pressed.
6. `docs/guide/FORMAT.md` (deck lists, a card's art in the margin and names are there too), and what Ai is told of it: `reader_guide`'s words in `neue-core/src/ai/ai_tools.rs`, and the `write-guide` skill
   in `neue-core/src/ai/skills/`.
7. Follow the compiler, then `git grep "Block::Objectives"`, a small kind that stands everywhere one must. The lanes `guide-book`,
   `guide-writer`, `guide-flow`, `guide-export` and `guide-reading` have to agree: no old case may differ.

## What breaks when done wrong

- **A stable id lost.** Notes, suggestions and links hang on a chapter's, a section's and a block's id. A rewrite keeps them.
- **Something of a chapter lost in a rewrite without a word.** A chapter written again that would take blocks out is refused with their names, until
  each is named as meant to go (`drops`), and what stood is kept first (`restore_chapter` puts it back). What a review took back is
  kept no longer. `neue-core --test guide_rewrite`.
- **A save over what somebody else wrote.** Every write takes the book's lock, reads the file again and changes only its part
  (`reader/shelf.rs`). A phone never writes a book the desk is writing.
- **Something of the person's in an export.** Notes, suggestions, private reviews and the chapters named `swarm-` stay home.
- **The person's own words written over.** Whatever writes a whole chapter goes through `own_kept::keep`, and whatever saves the person's hand notes it in
  `own_words`. `neue-pages --test guide_own_words`.
- **A suggestion cleared by a model's word.** It clears only when code sees its change in the book.
- **One of the two pages forgotten.** `book_html.rs` lays the book out; `guide_reading_html.rs` flows it under a home of its own. A change to what a
  guide says or shows goes through both, on a desk and on a phone.
- **Notes left behind**: whatever deletes or copies a deck's book does the same with what stands beside it.
- **A custom home's page trusted**: it runs shut in, with no way back into the app.

Its tests: in `neue-core/tests/` `guide_rewrite`, `read_back`, `guide_aloud`; in `neue-pages/tests/` `reader`, `guide_edits`, `guide_reviews`, `guide_pass`, `reader_shots`; the lanes that start `guide-`.
Look at a chapter's body on a phone, on a desk and in the PDF, not at the cover.
