# What the first ten hands of Shootout say, in a sentence (entry 118)

**Now.** After ten hands the results open with "Too early to call: 0 of 16 cards known within ±5 points", and then ten quiet lines about ranges and an
axis. A stranger found the best card, by looking for it.

**What will happen**, in the Rust app alone:
- **The page opens with what the numbers say already**: "Lantern looks best so far, going first. After 10 hands that is still a guess." The line about
  how many cards are known comes under it, quietly.
- The sentence is made by the app, from the same fit as the numbers under it, never by Ai. **A card is named only where it has the highest number on
  the page**, and stands over zero with every card and situation counted, as a call does but at a softer level (20 % in place of 5 %). Two that read
  the same are both named.
- **Where none does**: "No card stands out yet after 10 hands." Nothing is said before ten.
  (The first build named the best of the cards seen twice, and critic A found a wrong one so: three cards stood over it on the same page. The second
  asked only that its own 80 % range stand over zero, and Reviewer A found that answers drawn by chance named one on half the pages: the highest of a
  dozen often does.)
- **Once a card is called, the calls stand there as before** and the sentence is gone.
- **On a phone, two hands to choose from** are answered with *The upper one* and *The lower one*, as they already are lying down. "← This one" pointed
  at neither.

**Left until the switch.** The hint under a hand ("Swipe right for a win, left for a loss") should say that a long swipe is the clear answer. Six of the
studio's pictures hold those words, and only Kotlin can draw them again until then.

**Touches.** `pages/shootout/results.rs` (`best_so_far`), `pages/shootout/trial.rs`. **Lanes and pictures that move.** None.

**Proof.** `the_first_hands_name_a_card_only_where_it_stands_out`: the studio's answers at 10 to 25 hands, each held to the highest of every number, and at 120
the call alone. `answers_by_chance_name_a_best_card_seldom`: answers drawn by chance at 20 and 30 hands name one on at most 2 pages of 12. **Not tried:** a new reader on it, and the page looked at.
