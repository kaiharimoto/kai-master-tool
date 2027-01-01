# A person's own words in a guide that Ai updates (B1707)

Two of four strangers would not press *Update* in a guide, for fear that it takes away what they had written themselves. They were right: a chapter written
again under the same ids replaced a changed paragraph and a renamed heading, and nothing said so. 1.90.3 does the same, by reading.
This is what is built on `rust-work/r62-book`. Its tests: `neue-pages --test guide_own_words`, `neue-core --test own_words`.

![A desk](rust-work-r62-book/own-desk.png)

![A phone](rust-work-r62-book/own-phone.png)

## What it does

- **Noted**: what the person saves in the reader's own dialog, as a print of the words and the id of their place, in `ai/guides/<deck>.own.json`. It is theirs
  while it stands there word for word, or whole at another place. Words of a writing pass are Ai's, though the person picked them.
- **Held**: whatever Ai's tool writes, the person's words stand and the rest goes in, text by text: one of two notes, or one cell of a table. Each change waits in *Your yes or no* with both texts. A yes puts Ai's
  there and taking it back puts theirs back; a no, or nothing, leaves theirs. A chapter with such words is not taken out without a yes.
- **Asked for**: Ai may name a place in `theirs`. It counts only in the panel's own answer to a turn of the person's, which code reads off the turns. The new
  words are theirs again. In a crew, a study, a schedule and for Claude at the desk it counts for nothing.
- **Told**: Ai, as it reads; the person, by "Ai left 2 passages of yours as they were.", in the review after a run or in a note outside one. Words of theirs that
  were replaced all the same stand first in the review.
- **Shown**: *Yours*, off at first, on this device alone, turned on in the reader's tools or in *Update*. There it is let go of (*Let Ai change this*) or taken
  (*Mark as yours*), and at a chapter's or a section's heading all of it by one press: a guide that kai and Ai wrote together long ago is a press a chapter. The two
  words stand where the pointer is, and for a finger always, as *Highlight* and *Note* do. Nothing that leaves the app is drawn from it.
- **Two devices**: joined entry by entry, a letting go too. It is deleted and copied with the deck, and in its backup.
- **It does not read**, or a later app wrote it: Ai writes nothing in that guide, and says why.

## What it does not do

- **Words from before this**: the kept earlier versions cannot tell whose they are. They hold a chapter as it stood before each write of Ai's, and of what Ai
  left only one print for the whole chapter. So nothing is claimed; *Update* says so, and *Mark as yours* is the way.
- **An edit made in an older app** is not noted there, and the older print no longer fits: that passage is Ai's to change. To keep the mark, as Critic A would,
  the app would have to know that no older app's Ai wrote it, and it cannot.
- **Older apps' Ai** writes over them as ever. By reading, both older engines carry the file as they carry any other, the newer wins, and neither writes it.
- **The key tagline, the card aliases and the home's design** are not noted.

## Waiting for kept answers

The whole of parity, against fixtures with the branch's earlier waiting answers written: two lanes differ and no other. `ai-catalogue`, 1 of 323 cases, the new
parameter `theirs`. `ai-words`, 12 of 30, the new file in a deck's list of files. In `neue-pages`: `tools`, where that parameter moves each count of tokens by a
little, and the reader's `update` and `update-phone`, whose words are others. No state of the reader with *Yours* on is kept as a picture yet.
