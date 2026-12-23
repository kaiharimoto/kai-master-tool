# Your decks from the builder's bar

Row 6 of [the first hour](../usability/first-deck.md): "The list of decks is behind the word Builder".

**Built** on `improve/your-decks`, with `usability/first-deck` merged in, since both change the builder's bar and its menus. Not yet
read by a critic, nor tried by a stranger. The session of the first hour has read the design.

## Now

![Now: the title opens the index over the pool, and Decks is its second line](pictures/your-decks-now.png)

To put another deck on the builder: press `01 Builder`, press Decks, press the deck. **Three presses and two pages**, or two
presses after Ctrl 2 for someone who knows it. Three of the four strangers of the first hour took `01 Builder` for a heading
and found the list by guessing, and two of them hunted for New deck.

## Then

![Then: Decks before the deck's name opens the last eight decks changed](pictures/your-decks-then.png)

**`Decks…` stands before the deck's name.** It opens the last eight decks changed, the one on the builder in medium, each with
when it was changed; then `New deck` and `All decks →`. **Two presses, and the builder stays.** Under 900 px it is in More.

## What it touches

- `shell/bar.rs` (a page may stand something before its subject), `pages/builder.rs`, `pages/decks.rs`, `library.rs`, and
  `neue_store::deck_names`.
- Nothing stored, and no lane. `Decks` is a word more in every picture of the builder's bar on a desk or a tablet.

## What building it showed

- **Changes could be lost on the way to another deck**, in Kotlin and in Rust, with undo unable to reach them:
  - with Auto save on, any change made in the second and a half before;
  - whatever Auto save is set to, a press on the deck **already open** reads its saved copy over it. With Auto save off that
    is every change since the last save.

  Its critic found a third: an edit, New deck, then another deck. The empty deck asked nothing, and undo went with it. So it was with a
  deck imported, pasted or scanned.

  **One question is now asked before anything takes the builder's deck's place** (`library::keep_before_another`): a deck opened, a new one, or
  one read from a file, the clipboard or a code. What is there is saved first. When it cannot be, it stays and the page says why. A deck never
  saved, with Auto save off, is asked about, but for the ways of importing: there undo still takes it back, until another deck is opened.
- **When this is joined with `improve/one-opponent`**, a press on the deck already open has to tell Siding that it is the one chosen, which there
  is told where a deck is loaded (`library::chosen`). It is one call in `open_deck`.
- **The menu cost 39 ms over 300 decks** while it read every card of each. It reads names and times alone now: 0.11 ms.
- **The name stands where it did from 1,440 px up.** At 1,280 it moves right by 11 px and at 1,024 by 82, where it used to follow the
  title closely. A long name beside "Needs 40 more" is cut at 1,440 with or without this.
- **Import, Export, Picture and History leave the bar for More a little sooner**: in a window under 1,188 px,
  measured with the longer title, where it was under 1,096.

## How it is proved

- `tests/your_decks.rs`: two presses change the deck and the page never turns; the order, the one in medium and the ages; a deck
  of a web is left to its web's own switch; nothing runs into the name, and neither word is cut, at any width from 700 to 1,920;
  no change is lost, by either way in; one never saved is asked about.
- An edit is kept, or the deck stays, with Auto save on and off, whether the library can be written or not, by every way another deck comes.
- Eleven mistakes were planted in the first build. One got through, a word cut short at a narrow width, and has its test. Four more in the
  mend after its critic were all caught.
- **Not compiled here:** one line of the Android app, which reads a scanned code (`neue-android/src/asks.rs`).
- `neue-pages` whole but Shootout's suite and the webs' pictures, after the merge: 655 passed and 8 failed. The eight are those that hold
  pictures and words to Kotlin's. What differs in them is `Decks`, the name moved along where the title was close to it, and the
  setup and the phone's More, which the session of the first hour redesigned.
- **To come:** a stranger told "open your other deck".

## What it does not do

- It does not find a deck by a word: that is the Decks page's, and Ctrl K's.
- A phone has Decks along its foot already, and does not change.
- It leaves the title as kai worded it. Whether it should say that it opens is [asked apart](title-opens.md).
