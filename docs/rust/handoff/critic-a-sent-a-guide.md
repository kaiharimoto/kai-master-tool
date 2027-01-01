# Somebody was sent the link of a guide

1 January 2027, critic A, on `rust-work/r710a-sync` at `4b6a88cdcf`. The pages are the app's own **HTML** export of `fixtures/ui/reader/guide.json` (written by `guide_walk.rs`): **plain**, as a guide is until somebody gives it a home page, and **with a home**. Chromium alone: a phone (412 × 839), a desk (1280 × 800), a dark system, no scripts, A4. The
slow line is 400 kbit/s, 400 ms and a processor four times slower; the server did not compress, GitHub's does, which about halves it. Real guides are some times as long. Not walked: Safari and Firefox, a screen reader.

| Asked | Plain | With a home |
| --- | --- | --- |
| The first words stand after | **26 seconds** (1.3 MB before the first of them) | 5 seconds |
| All of it | 65 s, 3.3 MB | 31 s, 1.6 MB |
| One matchup | *Contents*, *Marsh Choir*: two taps, right there | The same, and *Find a passage* |
| One combo | *The lines*: one tap; steps, where it is stopped, the board after | The same |
| What a term means | A tap on *Parade* says it, and every place it is used; *Glossary* at the end | The same. Very good |
| The day after | **At the top, and nothing says where one was** | *Continue ↓* beside the chapter. As it should be |
| By keyboard | Everything reached in order, a clear ring, a card's words as one comes to it; no way past the cover's links | The same, with *Skip to the guide* first |
| A dark system | Black on white, as FORMAT.md decides | The same |
| No scripts | All of the text | All of the text |
| Printed, A4 | 13 pages, whole; a line cut in two at the head of some pages | **Spoiled, see 2** |

## Musts

1. **One footnote makes the page five times slower.** The plain page carries two spare fonts of 550 kB each, before its first word, as soon as one character is not in the app's own. Here that one is **¹**, the mark of a note, which the app sets itself: so every plain guide with a footnote has them. In `book_html.rs`: `fell_back`, `faces(… FALLBACK …)`.
   Any of three, the first being the least: draw the mark as a small raised 1 of our own font, as the page with a home does; put the spare fonts behind the text; take only the characters that are used.
2. **Printed, a guide with a home lays the roles' cards over the Side Deck**: pictures and sentences one on the other, on page 4, from a desk and from a phone. And *Hands to solve* prints "▸ Answer" and no answer: on paper they cannot be opened.

## Shoulds

- The plain page remembers where one was, as the other does. It is the page that most guides are.
- A link pasted into a chat shows its title and nothing else: no description and no picture in the page's head (`og:title`, `og:description`). The guide's one sentence ("One Made-up Lantern is a whole turn …") is made for it.
- On paper the text keeps the phone's column, a third of the sheet, 13 pages for a guide of three chapters. Two columns of cards, or the desk's width, would halve it.
- The heads of printed pages cut a line of text in the middle ("Extra Deck", "Tip"): a margin above, and a line kept whole.

Whoever had never heard of Neue finds their way in it: no word of the app stands in the page, and nothing asks for an account.
