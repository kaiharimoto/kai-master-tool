# A guide is read over for what it says again, by code (part of entry 8)

**Now.** kai said of a guide written by a crew: "not coherent or intelligent, just a bunch of stuff". Each chapter is checked as it is written, against itself alone:
a sentence said twice, word for word, is refused (`book_checks`). Nothing looks across chapters, where a crew that writes one at a time says the same thing
again in other words. This is from reading the code. It has not been measured on a real guide: those are kai's and are not here.

**What will happen.** One pure function reads the whole book and gives a list, each finding with its two places and the words themselves:
1. **Said again in another chapter.** Two sentences of eight words or more that share most of their runs of three words, in different chapters. Card names are taken as one word, so
   that two sentences about one card are not alike for its name. The chapter that comes later is the one to mend.
2. **A chapter that adds nothing**: half or more of its sentences are said in earlier chapters.
3. **A chapter about cards the guide gives no role**: of the deck's own cards its lines, hands and notes play, more than half stand in no role on the guide's front.
   A deck's groups mark no card as minor, so the entry's own wording cannot be built. The front's roles are the nearest thing the author has said.

At most twenty findings, the strongest first. **It is a list, never a verdict**: no mark, no score, nothing refused, and no model's opinion of the guide (AUTONOMY A1). A
summary at the end of the book, a caption and a quote repeat on purpose, so blocks of the kinds `abstract`, `objectives` and `caption` are not read.

**Who reads it.** `reader_guide`'s outline would carry it, and the author sees it in the guide's review. Both call this function; neither is built here (R6.7c and the reader's page).

**Touches.** `ai/report/book/said_again.rs`, new and Rust's own.

**Proof, as the critic asks.** A made-up guide of a real size: twelve chapters and some 12,000 words, on made-up cards, with thirty repeats planted (ten word for word, ten with a few words
changed, ten said wholly anew) and thirty pairs that only look alike (the same card, the same turn of phrase, the same numbers of other cards). To be kept: nine in ten of
its findings are ones a reader would call right, and every word-for-word repeat is found. How many of the reworded are found is written down, not aimed at.

**What a made-up guide cannot show:** how often a real one repeats itself, and whether kai would call the findings right. That needs kai's guides, on kai's desk, after it ships.

**Lanes that move.** None.

**For the critic.** Finding 3 is the weakest: a chapter on the cards a deck sides in would be named for it. Keep it, or leave it out?
