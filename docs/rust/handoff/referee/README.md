# The referee's and the players' mends, for the day after the switch

Twenty-two patches, Rust alone, in order, each with the test that failed first. Until the switch nothing of them goes into a crate of the lead's line.

**The base they need**: the lead's line at `f3272875cc` (30 December, 08:47 UTC). There all twenty-two apply clean, and `rust-work/r62-book` holds
them as commits, the first twenty-two after its last *Begin again from the lead's line*. **Patch 1 not applying is the sign of a wrong base**: `git am
--abort`, and find what is missing. If a later one does not, the line has moved since, and the file it names says where.

```bash
git am docs/rust/handoff/referee/*.patch
```

The tests are in `neue-core/tests/match_mends.rs`, one a bug by its number, but for B58 (`search/carry.rs`), B1068 (`tests/ai_vs_ai.rs`), B1192
(`tests/field_over.rs` too), the person's table (`neue-pages/tests/duel_search.rs`) and the versions' row (`neue-pages/tests/ai_ladder.rs`).

## What each changes in how the players play

| # | Bug | What is played differently |
|---|---|---|
| 1 | B1069 | Two monsters of equal ATK both go. Either order of the two may be typed, by a model too, and no prompt changes. `known` lets nothing of it by |
| 2 | B232 | The search Sets the cards it chose, and all of them. With it `known` is gone from `xtask/src/duel.rs` |
| 3 | B230 | A trigger that goes on as the last link resolves is resolved, and the other seat is asked about it first: more cues in any match, a model's as well |
| 4 | B231 | A search that cannot weigh its choices resolves its own link with first answers, where the table took it away |
| 5 | B233 | The greedy player, against which every rating is read, no longer loses the effect of the link under one that has resolved |
| 6 | B13 | The search no longer fears a Trap on the turn it was Set |
| 7 | B97 | A card put on the chain while it lies face-down is unknown to the search. Nobody can resolve such a link in a world, so it passes. Only a typed `link` makes one |
| 8 | B57 | "Your opponent chooses" one of several effects asks the opponent. No reference card says so, so neither the evening nor the ladder shows it. In a match the table still takes the first answer for the other player |
| 9 | B58 | Two places nobody knows are not one place. Held by its test; not looked for in the evening |
| 10 | B1035 | The search attacks a Set monster it cannot see. With no card to guess it by, it has 1,500 DEF: `worlds::UNSEEN_DEF`, its reason beside it |
| 11 | B1068 | No choice changes. Each seat's Normal Summons past the one of its own turn, those with too few Tributes for the printed Level, and second attacks by one monster are on its record (`byHand`, left out when there is none, passed by in an older build), at the match's end and where the records are read |
| 12 | – | A game or a series played before counts no more with a later one: `PAIRING` is 3. Without it the ladder a person has kept is rated together with the new one |
| 13 | – | `ladder-play`: the ladder of the bench played from the command line |
| 14 | B1069 | An attack answered by an effect is fought all the same, once the chain is over, and the same after any chain. Only what the battle destroys may be sent away for it |
| 15 | B1035 | The table turns an attacked Set monster up, at the person's table too and for a model's typed attack: in its controller's name, by neither player. The search no longer waits for the person to |
| 16 | B1192 | The search, a match's typed moves and the list of moves put a Field Spell over the seat's own, as a person does already. It was refused 34 times in the evening |
| 17 | – | A search version of the person's own whose verdict was won before stays in use. Its row says that it was won under earlier rules, and it is asked again when the ladder is next played (`GateRecord.pairing`, 2 where there is none) |
| 18 | – | A Ritual or a Fusion whose chosen materials do not make it is not lost: the table looks for others that do, 400 at most, and says so in the log. In a match only |
| 19 | – | Nothing: tests of what settles a battle and what holds one back, and the new names in `coverage.rs` |
| 20 | B1035 | The table turns an attacked Set monster up after its own moves too: a match's player who says nothing is passed for by the referee, and the battle was then never fought |
| 21 | – | Life points set outright ("lp 5900") settle a battle as those taken off do ("lp -2100"): the search dealt the damage once more |
| 22 | – | An attack answered by hand with a card that has no written effect is not fought by the app, which may not know that it was negated. It says so once in the log, beside the attack, and goes on with its turn; whoever knows applies the battle (`DuelBattle::held_back`) |

## What was kept and must be written anew, in this order

1. **The patches.** `cargo test -p neue-core --test match_mends --test ai_vs_ai --test field_over`.
2. **The games of the old pairing in three lanes' inputs and in two files of Ai's tools**, or their cases would only say that nothing counts. In the repository's root:

   ```python
   import re, hashlib
   F = 'fixtures/parity/'
   m = open(F + 'manifest.json').read()
   for l in ['ladder-book', 'match-series', 'search-ratings']:
       old = open(F + l + '.json', 'rb').read()
       new = re.sub(rb'(pairing\\*": ?)2', rb'\g<1>3', old)
       if l == 'ladder-book':  # The one version judged before was judged by games played as they are now.
           head, case = new.split(b'one judged before, its games all played', 1)
           case, n = re.subn(rb'(verdict(\\*"): ?\{)', rb'\1\2pairing\2:3,', case, count=1)
           assert n == 1
           new = head + b'one judged before, its games all played' + case
       a, b = (hashlib.sha256(x).hexdigest() for x in (old, new))
       assert a in m and a != b, l
       m = m.replace(a, b)
       open(F + l + '.json', 'wb').write(new)
   open(F + 'manifest.json', 'w').write(m)
   for l, many in [('ladder', 144), ('matches', 1)]:  # Ai's tools: what is kept there answers as before once its games count.
       p = f'fixtures/tools/{l}.json'
       new, n = re.subn(rb'(pairing\\*": ?)2', rb'\g<1>3', open(p, 'rb').read())
       assert n == many, l
       open(p, 'wb').write(new)
   ```

   The script also marks one kept verdict as won by today's rules: without it the planted mistake "a candidate judged again" is no longer caught.
   `duel-stores` holds a game of the old pairing too and is not in it: its case "1 the ladder's book" is a file as an older build wrote it. Its answer is written in step 3.
3. **The lanes' answers**, which ask for `fixtures/SWITCHED`:

   ```bash
   cargo xtask parity --lane duel-evening,duel-hands,duel-stores,ladder-book,match-door,match-run,match-table,search-ladder,search-versions,search-worlds --write
   cargo xtask parity
   ```

   Twenty-one answers are written: `duel-stores` 1, `ladder-book` 9, `match-run` 2, `search-versions` 2, `search-worlds` 2, one in each of the others but
   `match-series` and `search-ratings`, which step 2 alone makes whole. The whole run must then say `parity: 407 lanes, 71714 cases, 0 differing` (the numbers of
   that base). Before steps 2 and 3 it says 69 differing, in those twelve lanes and in no other.
   Then two pictures of a finished match, `match-over` and `match-over-phone`, whose words say since patch 11 what was typed past the rules:

   ```bash
   NEUE_ANSWERS_WRITE=1 cargo test -p neue-pages --test duel_shots
   ```

   On the phone those words take three lines more and the table stands lower, whole.
4. **The evening and the hands**: `cargo run --release -p xtask -- duel-gate --out r.txt`, read, then `duel-gate --write` (12 minutes on four threads),
   and `duel-gate --hands --write`. The evening's print here was `1981cb6951a4e245`; the hands' was `3d65c122e156b3fe`, 100 of the 1,000 tables not as kept (patches 14 and 16).
   **Both runs without `--write` end red here, and are meant to**: "the duel gate failed: … of 1000 duels are not as kept" (731 of the evening's with the first
   nineteen patches). Read what moved; the `--write` after each is what makes them green.
5. **Kotlin's players, call by call**, which nothing writes in Rust, go:
   - `fixtures/whole/ladder` (three files);
   - in `.github/workflows/rust.yml`, as `switched.sh` leaves it, the step *The ladder's players against Kotlin's at Fast and Strong* (`ladder-gate`), and in
     the step *The whole games that are kept* the three names `ladder/games.jsonl ladder/cues.jsonl ladder/kotlin.txt`: it unpacks each by name and
     fails without them;
   - `xtask/src/ladder.rs` and the command `ladder-gate` in `xtask/src/main.rs`, since nothing is left to feed them, and the word of it in `xtask/src/mapper.rs`'s head;
   - `tools/rewrite/switched.sh` (lines 40, 116 and 122) and `whole-games.sh` run before the switch and are over by then; both are only wrong if played again;
   - the pages that name it: `docs/rust/start/areas/duel.md:59`, `docs/rust/start/workflows.md` (32 and 65), `docs/rust/R0.md:105`. `docs/rust/R4.md` (227 and 451) is
     the record of what was, and stays.

   `fixtures/whole/trace` and `trace-gate` stay, since the engine moves as it did. In the ladder's place stand the evening and the lane `search-ladder`.
6. **The ladder**: `cargo run --release -p xtask -- ladder-play --book ladder.json` (two minutes). Then the verdict on version 1, and the table of `docs/phases/E.md`.
7. `BUGS.md`'s rows, and *Mended together after the switch* in `LATER.md`.

2 and 3 were played through here with a `fixtures/SWITCHED` of my own, and put back.

## What was seen with all of them in, on the base of 26 December

**The evening, all thousand duels** (`duel-gate --rules`, 13 minutes): 0 rules of the game broken with nothing let by as known, and no link left unresolved. 32 times the
table chose other materials for a player.

**The ladder, a reading and no verdict** (264 games, bench `d9ee52917657`), the same as with the first thirteen patches and the first nineteen. Before: `docs/phases/E.md`, played in Kotlin.

| Player | Elo now (95 %) | Before | Points now |
|---|---|---|---|
| Search v0 · Fast | 1,168 (1,093–1,242) | 1,185 | 58 % |
| Search v0, guessing nothing · Fast | 1,164 (1,080–1,247) | 1,146 | 61 % |
| Search v1 · Fast | 1,152 (1,069–1,235) | 1,228 | 59 % |
| Search v0 · Strong | 1,133 (978–1,288) | 1,178 | 46 % |
| Greedy | 1,000 | 1,000 | |

**Version 1 against version 0: ahead on 2 deals, behind on 3, even on 19, p 0.812.** Before it was 6, 1 and 17, p 0.062. So the lead that had just missed the bar is
not there. Both are clearly ahead of the greedy player (10 deals to none, 14 even). No two of the searches can be told apart, nor can it be said that
guessing the other hand helps (4 to 2, p 0.343), or that Strong does.

**Tests**: clippy clean; `match_mends`, `ai_vs_ai`, `field_over`; the pages' duel and ladder tests; the lanes' own. `coverage` among them.

## Not done

- `cargo xtask mutants` over the moved lanes. Each of the 8,620 planted mistakes still finds its text. The two
  whose text patch 17 changed were tried by hand after step 3, and both are caught.
- A match played by two real models.
- In a match a Set monster is turned up though such an unwritten card may have negated the attack (patch 22): the match's table holds no book of the written effects.
- In a match the first answer is still taken for the other player's choice (B57), and materials are chosen again there only, not at a person's table.
- Several Field Spells picked and Set at once are not told of B1192.
- On `f3272875cc` each patch was tried by itself: clippy clean, its test passing with it and failing (or not building) without it, but for 19, which is tests alone. Steps 2 and 3
  were played there too and put back. Steps 4 and 6, the evening, the hands and the ladder, are of the base of 26 December: their numbers above were not played again.
