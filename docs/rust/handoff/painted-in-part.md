# Only what changed is painted (LATER 24)

By r76b, 31 December. Read by `hunt/pages`, whose eight changes are in it. Points 1 to 5 are built on `rust-work/r76b`; 6 is not. Nothing of it is on the
lead's line yet.

**The rule**: the same picture to the last point. A frame that is painted whole though little changed is fine. One stale point is not.

## What was measured before it was thought out

Every state of every page (862 of them), twelve random boxes each, painted again inside the box alone and held to the whole page. Two ways that
look right are not:

| How | Boxes that differ | Why |
| --- | --- | --- |
| The page painted again with the canvas clipped to the box | about 2 in 100, by up to 56 levels of 255 | Skia works out a curve or a turned edge by whether it lies whole inside the clip |
| The same, the clip a region whose far corners are the window's | about 2 in 100, most by 1 level | A row that the clip cuts in two is blended in two pieces, and rounded otherwise at their ends |

So **no clip is right that cuts through something drawn**. What is right by its nature is the same call under the same clip.

## The form

1. **What touches a changed box is drawn whole**, as in a whole frame: the same calls, the same order, the same clip. What touches none is left out.
   It is drawn on a sheet of the window's size, apart from the window, and **only the changed boxes are copied** from there. Outside them the sheet
   holds rubbish, and nobody sees it. A sheet's memory is taken where it is written, so a small change costs little of it.
   Two things alone are cut to the boxes: the page's paper or Material's picture, and a ground of one opaque colour on whole pixels. Every point
   of those is what it is whatever is beside it.
2. **Nobody says why a frame is asked for.** Each part that may be drawn otherwise with nothing laid out says what it is drawn from now (`tells`):
   a foiled face its light, Ai's face its pose. **It is drawn from that very answer**, so a clock or a light read twice in a frame cannot part the two. The
   answers and the boxes of the last painting are kept. One that differs makes its old box and its new one changed. So a wrong reason for a frame cannot
   leave a stale point; only a part that keeps silent can.
3. **A part that has not been looked at is unknown, and a page with one is painted whole.** A `Painter` is made in one of three ways:
   - `Painter::still(draw)`: draws from what it was made with and nothing else. The page is laid out again when that changes. A law names every file that
     makes one (`neue-kit/tests/law.rs`, `STILL`): each was read for anything it looks up as it draws.
   - `Painter::tells(says, draw)`: `says` answers what it is drawn from now, and `draw` is given that.
   - `Painter::unknown(draw)`: anything else. Whoever writes a new one and does not think about it takes this, and loses nothing but time.
   A `Fade`, `Layer`, `Layered` or `Over` is asked for its value as it is painted anyway, so that value is its answer, and what is in it is changed where it was and where it is. A `Through`, which has the
   whole of its box recorded and draws it as it likes, is unknown.
4. **How far a part reaches** is what its box is, for a face and a ground, which never leave it. For words and for any other painter it is what Skia
   says of its recorded calls, asked once and kept with the page. Where it cannot be said (a layer with perspective), it is drawn.
5. **The words by the pointer and the focus mark** stand over the page. The old place and the new one are changed when they differ from the last.
6. **A page that was laid out again** is painted whole at first. Then the second step: a tree laid out again is held to the one before it, box by box. The same
   words (kept by `set.rs`, one `Rc`), the same ground, the same place, and a painter that says it was made from the same are the same; the rest is changed.
   That covers a row under the pointer, a field typed in, a switch. It is built only once the first step is read.

**The whole window** is painted, as today: the first frame, another size or density, another look, a step of Material's ground, a page with an unknown part, a
page laid out again (until step 6), more than a quarter of the window changed, and wherever the window's own buffer is not known.

## A face in a frame painted in part

- Its box is whole or not in the changed ones at all: a foiled face that is touched and is not kept makes its whole box changed, so what is
  read back to be kept (`Foiled::upright`) is never read out of rubbish.
- `Key::part` stays what an edge of the page leaves of it. The canvas has the window's clip and not the changed boxes', so it needs no change.
- `Lights::painted` puts a face at the end of its list, by which the topmost under the pointer is found. In a frame painted in part it keeps its place.
- `Lights::paints` counts the paintings that say which faces left the page. A frame painted in part counts none.
- A card afloat takes its sheet's turn at every painting (`Lights::afloat`): it says another number each time.

**A net under it**: once a page last painted in part has stood still for a second and a half, it is painted whole, once (`Host::heals`). The tests run without it.

## The window's own buffer

| System | What is known of it | What is done |
| --- | --- | --- |
| Windows | `softbuffer` keeps one picture; after a first frame of its size it holds that frame (`age` 1) | In part. Only the boxes are handed over (`present_with_damage`) |
| Linux, X11 | The same, one picture. A window uncovered by another has lost what it showed | In part, and all of it handed over |
| Linux, Wayland | Two or more in turn, each with its age | The boxes of as many frames as it is old, together; whole past four |
| A Mac | A new one, empty, for every frame (`age` 0) | Whole, as today. A picture of our own to copy from is 59 MB on a Retina screen, for a gain nobody could measure here |
| Android | A graphics chip draws it, and the page's shading costs a processor nothing there | Whole, as today |
| The Lounge's page | One sheet of its own that nobody else writes to | Whole at first. It could be in part later, by the same call |

`age` 0, another size, or a frame that was not handed over makes the next whole. Nothing here takes the word of a system that says nothing.
A frame the system itself asks for, nothing having changed, paints nothing and hands over all of it.

## How it is proved

- **Every state of every page**, painted whole, then changed boxes of all sizes and places painted in part over a sheet full of a colour no page has: the
  same to the last point. Each kind of the unknown is counted, so a page that is never painted in part is seen.
- **Two of the same page, played by one random hand**: moves, wheel, presses, keys, the light, a clock moved by hand. One is painted whole every frame and one as
  the window would, and they are held to each other after every frame, on every page, at a desk and as a phone. A seed that fails is kept as a test.
- **A buffer that is old**: the same run with two and three buffers in turn, and one that forgets.
- **What runs by itself is short** (`partly.rs`, ten seconds in a debug build); the long plays are its module `long`, by the line at its head.
- **Planted mistakes**: a number that says nothing of a face's light, a box a pixel short, an age taken for one less, the paper left out. Each has to be noticed.
- Time and memory before and after by `weak_machine.rs`, the same table as in [my note](rust-work-r76b.md).

## What it is worth

The middle move of a pointer at 3840 by 2160, two cores and no graphics card (`weak_machine.rs`, `WHOLE=1` for before), in milliseconds. **The numbers here and in my note
before 31 December, 07:30 were wrong for the builder** (16 to 19 and 0.6): that table never let the clock turn, so no card near the hand leaned, and in the app they do.

| Where the hand is | Whole | In part |
|---|---|---|
| The builder's deck, whose cards lean (`frame/dialog`) | 46 | 44, most of them still painted whole |
| Ai's panel beside the builder (`ai/tables`) | 38 | 38 |
| A duel's field (`duel/field`) | 7.8 | 9.0 |
| Siding (`siding/siding`) | 17.3 | 0.9 |
| The reader (`reader/at-text`) | 15.3 | 2.6 |
| A card opened large (`building/view`), in Material | 23, 37 | 0.7, 0.7 |

So a page that lies still gains nearly all of it, and a deck under a hand nothing: ten to twenty cards lean there, each drawn and foiled anew, and that is the cost.

**What was tried on the cards that lean**, 2 ms each on one core, about 0.9 of it foil and the rest Skia's own drawing of the picture and the foil's shape:

- Passing over the stretches of a row with no foil: 12 to 18 % less a foil, to the byte the same. Kept; a whole frame gains little more than the noise.
- The foil from a sheet for ten frames, as a card afloat in zen has it: 38 to 42 ms for 37 to 45, within the noise, and another picture. Not kept.
- Several cards at once: Skia's pictures may not go to another thread without `unsafe`, which is forbidden here. Not tried.
- With four cores and not two, such a frame is 34 ms, since the foil is already shaded by several.

**The wheel over the deck** (50 to 70 ms) is the same thing: another size for all 71 cards, about half a millisecond each lying flat, and 18 of them leaning. A flat
card's foil is already shaded once for all of a size; the rest is Skia making each picture smaller. Looked at in a profile (`WHEEL=1`), nothing done twice was found.

**A card shown full screen**: by its art alone 142 ms, now 64. Its foil was a sheet as large as the window, cleared and looked through for next to none; now as much of it is
made as holds any. The whole card is 60 to 80, Skia's own drawing of one large picture.

What is left is a graphics card, or fewer cards leaning, which is the look and so kai's.

## Point 6 in full: a page laid out again

A row under the pointer, a letter typed, a switch: the page is laid out anew and nearly all of it is what it was. Measured at 3840 by 2160, such a move
costs 10 to 20 ms, of which laying out is 3 to 6.

1. **The page that was painted is kept until the next is painted**, whole, with what it said. While it stands its `Rc`s stand, so an address says who somebody
   is. It is let go of with the window's size, the look, the density, a step of Material's ground, and when the system wants memory.
2. **The two trees are walked together from the top.** Two boxes are the same when everything of them but their children is: their place, ground, clip, layers'
   answers, words (the same `Rc` from `set.rs`, drawn from the same point), caret, what is chosen, and their painter. Where they are not, what each draws itself is
   changed, where it was and where it is. Where they have not as many children, or a layer or a fade answers otherwise, all of both is.
3. **A painter is another each time a page is laid out**, so it is made from one value (`Painter::made(value, draws)`), compared as an answer is and handed to `draws`, which is a
   function and no closure: it has nothing else to draw from, so nothing can be left out of what is compared. One that is not made so is changed in its box. Only a card's picture, its foil and the marks on it need to: they are what a page has a hundred of.
4. **The cards under the pointer** are told by painting them (`Lights::painted`), and a page laid out anew forgets where they were. So
   the page says where every card stands as it is asked how it stands, and painting tells it nothing more. The order is that of painting, the child that is over the others last.
5. **What is not the tree's** is as it was: the words by the pointer, the buffers' ages, a quarter of the window, one whole frame at rest.

**How it is proved**: the twins as they are, which lay out again at most turns, with every state of a page (`NEUE_ALL`) once; the same hand over the lists that grow and shrink; and
planted mistakes in each thing compared, for a field left out of the comparison is what this can go wrong by. **A field added to `Placed` that nobody compares** fails to
build: the comparison takes the struct apart by name.
