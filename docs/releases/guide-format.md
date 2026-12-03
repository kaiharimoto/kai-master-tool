# Release notes fragment — the guide's format (`claude/guide-format`)

*A fragment for the joint release with the Seminars and the Heavy Swarm; the coordinating session folds it into that
release's notes.* kai's choices are `docs/guide/FORMAT.md`: direction A, "Column", on one Swiss grid. It changes `:core`
and Neue's shared code, so it ships on both tracks.

## Changed
- **The guide's PDF is on the phone's grid** (slice 1). Still the 400 × 866 pt phone page — the phone's scroll cut into
  pages, 1 pt to 1 px — now on six columns with an 8-point baseline and body type at 16/24, the size it is read at on a
  phone. Sections no longer start a page: chapters do, and sections run on after them, a head never left at a page's foot.
  Every left edge is a column's (heads, words and labels on the first; the contents' titles on the second), one type scale
  of six sizes, nothing under 11 pt in the page's own words. A labelled passage puts its label over it rather than in a
  margin. Pictures are laid out at the column's full width; their own type joins the grid in the next slice. Each card's
  picture is one object in the file, drawn wherever it appears.

## Stored data
- **A guide with a block from a later version still reads.** Until now a book was read in one piece, so one block of a kind
  the build did not know made the whole guide read as nothing — and Ai's next write to the guide started from an empty book
  and wrote it over the synced file. Now each block is read on its own: one this version cannot read is kept exactly as it
  was written, drawn as nothing, and written back unchanged. And a guide file that is there but cannot be read is never
  written over: `reader_guide` says so and stops. **No stored shape changes**: `guides/<deck>.book.json` is written as
  before (held in `OldDataTest`).
