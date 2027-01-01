# A day on a train's line (critic A, 1 January)

The real window at `bf7d6a03de` in a network of its own: 400 kbit/s, shared by everything, with tunnels in which nothing arrives at all. A stand-in answered for every server; its card list is as long as the real one (13,000 cards, 3.9 MB packed) and made up. Where a thing was read and not run, it says so. Not walked: a real train, Windows, macOS, a phone's own radio.

| What | How long | What says it goes on | Judged |
|---|---|---|---|
| First start, the card list | 70 s | *Fetching the cards* in the pool, a bare "30%" in the bar | goes on, says too little (4) |
| The list in a tunnel of five minutes | ends after 5 min | the same words, "14%" standing still | then right: "The internet is there, but the cards did not come whole. It tries again by itself", and a minute later it did |
| The first screen of cards | 8 s | the cards, one after another | good |
| The check of Ai's key | 2 s | *Checking* | good |
| Ai answers | the first words after 5 s | *thinking*, *writing* | good |
| A tunnel in the middle of an answer | **15 min**, the line back after 3 | "nothing heard from the model …", cut off | looks dead, and is (2) |
| A guide is published | minutes | *Publishing…* and nothing else | looks dead (3), and may take the pictures off the page (1) |
| The Lounge opened by a friend (read) | about 70 s for 3.3 MB | "The Lounge is loading, 40 %", and "The line to the host was lost. Asking for the Lounge again" | good; only 30 s of silence end it, never the whole time |
| A duel in the Lounge | walked before by hunt/duel and r712 on lines worse than this | *Online*, "That is on its way" | LATER 44 stays |

## Must

1. **A guide published on a bad line loses its pictures, and the app says it is published.** `guide_page::html` leaves out every picture that does not come, without a word. Run with `site.rs`'s own made-up GitHub: a guide was up with its picture; one word was changed and *Update* pressed while no picture could be had; the page that went up has none, and the app says "Published … It shows there in a minute or two." Whoever reads the site sees empty cards until somebody notices. A picture that was had once is kept here, so it takes a card new to the guide, a new computer, or a cleared cache.
   Right: where a picture could not be fetched because nobody answered, nothing goes up, and what is up stays: "4 cards' pictures did not come, so the page that is up was left as it is. Try again on a better line." A card that has no picture at all (the server says so) is no reason to stop.
2. **After a tunnel Ai waits a quarter of an hour for a connection that is gone.** The line was back after three minutes and the other end had long let go; the app waited out its 15 minutes of silence (`anthropic.rs`, `TIMEOUT`). Then it ends well: what was written is kept, and "Say “go on” for the rest."
   Right: the system asks after the connection while it is quiet, as it does at the duel's table and the Lounge's door (`alive.rs`). Not with their 25 seconds: a short tunnel is lived through. About two minutes. A model that only thinks for long is not touched by it, since the computer at the other end answers by itself.

## Should

3. **Publishing has three minutes for the whole page, and says nothing of how far it is.** Run with the app's own carrier: a page of 3 MB (4 MB as it is sent) at 150 kbit/s ends after 180 s with "The site could not be reached: GitHub did not answer", which is not so; at 400 it takes 85 s. Every try begins anew. Right: as long as something goes, it goes on; a minute in which nothing goes ends it. And the words: "Publishing… 12 of 60 pictures", then "Publishing… sending the page".
   By reading, the same three minutes hold for each file of a sync, and five for the card list and for a new version's installer. The installer goes on from where it was, so 100 MB at this speed is seven presses. The card list begins anew, so under about 100 kbit/s it never comes at all. One cure for all of them: a limit on silence, not on the whole.
4. **While the first cards come, the page speaks of cards that are not there.** At the smallest desk window the pool is closed at first. What is seen is "Right-click a card in the pool", "1 issue" and "30%", and the 30% says only *Settings* when pointed at. Right: in the empty deck "The cards are coming: 30%", and the same as the words of the number.
5. **"nothing heard from the model …"** is cut before the one thing that matters, how long. Right: "No answer for 4 min", which fits.

## Good

The first start can be gone through whole while the cards come. Every failure met had words that were so, except the one under 3. Nothing that was written got lost, not even half an answer.
