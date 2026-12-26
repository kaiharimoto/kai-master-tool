# What the first ten hands of Shootout say, in a sentence (entry 118)

**Now.** After ten hands the results open with "Too early to call: 0 of 16 cards known within ±5 points", and then ten quiet lines about ranges and an
axis. A stranger found the best card, by looking for it.

**What will happen**, in the Rust app alone:
- **The page opens with what the numbers say already**: "Lantern looks best so far, going first. After 10 hands that is still a guess." The line about
  how many cards are known comes under it, quietly.
- The sentence is made by the app, from the same fit as the numbers under it, never by Ai. The card is the one with the highest number, in any
  situation on the page, of those that were in two hands at least and look half a point better or more. Two that read the same are both named; of three
  or more level nothing is said, and nothing before ten hands.
- **Once a card is called, the calls stand there as before** and the sentence is gone.
- **On a phone, two hands to choose from** are answered with *The upper one* and *The lower one*, as they already are lying down. "← This one" pointed
  at neither.

**Left until the switch.** The hint under a hand ("Swipe right for a win, left for a loss") should say that a long swipe is the clear answer. Six of the
studio's pictures hold those words, and only Kotlin can draw them again until then.

**Touches.** `pages/shootout/results.rs` (`best_so_far`), `pages/shootout/trial.rs`. **Lanes and pictures that move.** None.

**Proof.** `the_first_hands_say_which_card_looks_best_and_that_it_is_a_guess`: after the studio's ten answers the card named has the highest number, and after
120 the call stands alone. **Not tried:** a new reader on it, and the page looked at.
