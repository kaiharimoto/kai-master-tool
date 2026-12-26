# The referee's and the players' mends, for the day after the switch

Thirteen patches, Rust alone, one a bug and in order, each with the test that failed first. They stand on the base with
`hunt/duel`'s `f181eb1f3` in it (its judge and `known`). Until the switch nothing of them goes into a crate.

```bash
git am docs/rust/handoff/referee/*.patch
```

The tests are in `neue-core/tests/match_mends.rs`, one a bug by its number, but for B58 (`search/carry.rs`) and B1068 (`tests/ai_vs_ai.rs`).

## What each changes in how the players play

| # | Bug | What is played differently |
|---|---|---|
| 1 | B1069 | Two monsters of equal ATK both go. The law asks the log which attack is still being settled, so either order of the two may be typed, by a model too, and no prompt changes. `known` lets nothing of it by |
| 2 | B232 | The search Sets the cards it chose, and all of them. With it `known` is gone from `xtask/src/duel.rs` |
| 3 | B230 | A trigger that goes on as the last link resolves is resolved, and the other seat is asked about it first: more cues in any match, a model's as well |
| 4 | B231 | A search that cannot weigh its choices resolves its own link with first answers, where the table took it away |
| 5 | B233 | The greedy player, against which every rating is read, no longer loses the effect of the link under one that has resolved |
| 6 | B13 | The search no longer fears a Trap on the turn it was Set |
| 7 | B97 | A card put on the chain while it lies face-down is unknown to the search. Nobody can resolve such a link in a world, so it passes. Only a typed `link` makes one |
| 8 | B57 | "Your opponent chooses" one of several effects asks the opponent. No reference card says so, so neither the evening nor the ladder shows it |
| 9 | B58 | Two places nobody knows are not one place. Held by its test; not looked for in the evening |
| 10 | B1035 | The search attacks a Set monster it cannot see. In a world with no card to guess it by, it has 1,500 DEF (`worlds::UNSEEN_DEF`). A match's table turns the monster up; at the person's table the search waits for them to |
| 11 | B1068 | No choice changes. Each seat's Normal Summons past the one of its own turn, those with too few Tributes for the printed Level, and second attacks by one monster are on its record (`byHand`, left out when there is none, passed by in an older build), at the match's end and where the records are read |
| 12 | – | A game or a series played before counts no more with a later one: `PAIRING` is 3. Without it the ladder a person has kept is rated together with the new one |
| 13 | – | `ladder-play`: the ladder of the bench played from the command line |

**Two choices of mine to look at.** The 1,500 DEF is a guess: a lower one attacks more. And a verdict that a search version of a person's own
got before (`duel/search/value-<n>.json`) stands, though it was won by the old rules; I left it, since it is their data.

## What was kept and must be written anew, in this order

1. The patches. `cargo test -p neue-core --test match_mends --test ai_vs_ai`.
2. The two lanes whose cases hold games of the old pairing, or they would only say that nothing counts. In the repository's root:

   ```python
   import re, hashlib
   F = 'fixtures/parity/'
   m = open(F + 'manifest.json').read()
   for l in ['ladder-book', 'match-series']:
       old = open(F + l + '.json', 'rb').read()
       new = re.sub(rb'(pairing\\*": ?)2', rb'\g<1>3', old)
       m = m.replace(hashlib.sha256(old).hexdigest(), hashlib.sha256(new).hexdigest())
       open(F + l + '.json', 'wb').write(new)
   open(F + 'manifest.json', 'w').write(m)
   ```

3. `cargo xtask parity --lane duel-evening,match-door,match-run,match-table,search-ladder,search-worlds --write` (it asks for
   `fixtures/SWITCHED`). Eight cases of 489: 1, 1, 2, 1, 1 and 2. After it the eight lanes are whole. The other hundred lanes of duels, effects,
   the goldfish, the Mapper and Shootout do not move.
4. The evening: `cargo run --release -p xtask -- duel-gate --out r.txt`, read, then `duel-gate --write` (12 minutes on four threads).
   `hands.txt` does not move.
5. `fixtures/whole/ladder` and the step `ladder-gate` go: they hold Kotlin's players call by call, and nothing writes such a trace in Rust.
   `fixtures/whole/trace` and `trace-gate` stay, since the engine moves as it did. In their place stand the evening and the lane `search-ladder`.
6. The ladder: `cargo run --release -p xtask -- ladder-play --book ladder.json` (two minutes). Then the verdict on version 1, and `docs/phases/E.md`'s table.
7. `BUGS.md`'s rows, and *Mended together after the switch* in `LATER.md`.

2 and 3 were played through here with a `fixtures/SWITCHED` of my own, and put back.

## What was seen with all of them in

**The evening, all thousand duels** (`duel-gate --rules`, 12 minutes): 0 rules of the game broken, and nothing let by as known. Of the first 400, 14 still
say that a link was not resolved (28 with only the first five patches in); each is the wanderer, who gives any answer, a wrong one too, and none is between
the search and the greedy player. With only the first five patches 119 of those 400 ended by a concession or an empty Deck; with all of them 55, the rest on life points.
`--hands`: 1,000 as Kotlin's.

**The ladder, a reading and no verdict** (264 games, bench `d9ee52917657`). Before: `docs/phases/E.md`, played in Kotlin.

| Player | Elo now (95 %) | Before | Points now |
|---|---|---|---|
| Search v0 · Fast | 1,168 (1,093–1,242) | 1,185 | 58 % |
| Search v0, guessing nothing · Fast | 1,164 (1,080–1,247) | 1,146 | 61 % |
| Search v1 · Fast | 1,152 (1,069–1,235) | 1,228 | 59 % |
| Search v0 · Strong | 1,133 (978–1,288) | 1,178 | 46 % |
| Greedy | 1,000 | 1,000 | |

**Version 1 against version 0: ahead on 2 deals, behind on 3, even on 19, p 0.812.** Before it was 6, 1 and 17, p 0.062. So what looked like a lead that had just
missed the bar is not there. Both versions are clearly ahead of the greedy player (10 deals to none, 14 even). No two of the searches can be told
apart, nor can it be said that guessing the other hand helps (4 to 2), or that Strong does.

Not done: the wrong ports of these lanes (`cargo xtask mutants`), since their answers are Kotlin's until step 3. Each still finds its words. A match played by
two real models was not tried. The ladder and the evening were played before the last change to B1068's count, which no player of either reads.
Each mend was tested as it was made and the whole set at the end; after the commits were put in their last order only the end was built.
