# A guide is read over for what it says again, by code (part of entry 8)

**Now.** kai said of a guide written by a crew: "not coherent or intelligent, just a bunch of stuff". Each chapter is checked as it is written, against itself alone:
a sentence said twice, word for word, is refused (`book_checks`). Nothing looks across chapters, where a crew that writes one at a time says the same thing
again in other words. This is from reading the code. It has not been measured on a real guide: those are kai's and are not here.

**What happens now.** One pure function reads the whole book and gives a list, each finding with its two chapters and the words themselves:
1. **Said again in another chapter.** Two sentences of eight words or more, in different chapters, that have four in five of the longer one's words in common, in the same order. The
   later one is the one to mend. They are never called the same when they differ in a number, a name, "first" or "second", "not" and its kind, your side against theirs, or one word
   that carries something against another in the same place ("draw" and "discard").
2. **A chapter that adds nothing**: half or more of its longer sentences, four at least, are said in earlier chapters. That is one line, in place of its sentences.

At most twenty findings, the strongest first, and how many more there were. **It is a list, never a verdict**: no mark, no score, nothing refused, and no model's opinion of the
guide (AUTONOMY A1). A summary at the end of the book, a caption and a quote repeat on purpose, so blocks of the kinds `abstract`, `objectives` and `caption` are not read.

**Who reads it.** `reader_guide`'s outline would carry it, and the author sees it in the guide's review. Both call this function; **neither is built yet** (R6.7c and the reader's
page), so nobody sees the list today.

**Touches.** `ai/report/book/said_again.rs`, new and Rust's own. No lane moves.

**Measured** (`tests/said_again.rs`), on made-up guides of twelve chapters and 780 sentences of filler, five of them, with these planted:

| Planted | Named |
|---|---|
| 10 sentences said twice word for word | 10 |
| 10 with a word or two changed | 8 |
| 10 said wholly anew | 0 |
| 30 pairs that only look alike, 18 of them a number, a name, a "not" or an order apart | 0 |
| 10 rules said again where they are needed, as a guide should | 10 |

**What it cannot do.**
- It cannot tell a rule rightly said again from an idle repeat: all ten are named. With them in the guide, the first twenty lines are ten of one and ten of the other, and eight
  reworded repeats wait behind them. The reader judges, which is why it is a list.
- It does not know that two sentences mean the same. A crew that says one thing twice in new words is not caught, and that may be the greater part of what kai saw.
- The rule was set on these same pairs: the bound of four in five, and the two rules of a swapped word and a swapped side, came after seeing which pairs a looser one got wrong. So
  the noughts above are no measure of how it does on sentences it has not seen. The critic's own chapters are that measure.
- A made-up guide cannot show how often a real one repeats itself, nor whether kai would call the findings right. That needs kai's guides, on kai's desk, after it ships.

**Left out.** A chapter about cards the guide gives no role (the critic: a chapter on siding would be named for it), and the same sentence with a different number in two chapters.
