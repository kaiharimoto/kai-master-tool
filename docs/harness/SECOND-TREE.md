# The second tree: everybody lays their own

By the lead, 1 January 2027. The first joined tree is `rust-work/r710a-sync` at `8a6c809e28`. Some 260 commits with a reader's yes came after it. One
session laying them all would take a day and more, and would settle each clash without knowing what was meant. So **each owner lays their own**, all
on the same ground, and r710a-sync puts the seventeen series one on another in the order below. It joins the line only after the switch, as the first tree does.

## How

```
git fetch origin rust-work/r710a-sync
git worktree add /tmp/laid 8a6c809e28 --detach      # or any folder of yours outside the repository
cd /tmp/laid && git cherry-pick <your commits, in order>
```

1. **Which**: your row, oldest first, pairs together. The row was made by the lead's list, not by looking at your branch: **whatever of yours has a yes and is neither in the tree nor in the row goes in too**, and what is in the tree already comes out empty and is left out (`--skip`). A commit that has no yes stays out and is named.
2. **A clash** is settled by what both sides wanted, never by taking one file whole. `docs/rust/BUGS.md` and the other lists stay as the tree has them; your own handoff page comes along.
3. **Kept answers and pictures are made once, by r710a-sync, at the end.** Leave yours out, and say which tests wait for them.
4. **Asked before it is handed on**: format, whole clippy over what you touched and what uses it, `cargo test` of those crates, the laws (`neue-kit --test law`, `neue-lanes --test rest_law --test settings_places --test coverage --test log_law --test stale --test guest_law`: the last one caught B1647's laying), and where a file of `neue-android` moved its lint too. Tests counted before and after: which are gone is said.
5. **Pushed on your own branch**, without force and without a new branch, as a merge whose tree is the laid one:

```
git push origin "$(git commit-tree 'HEAD^{tree}' -p origin/<your branch> -p HEAD -m 'Stand on the joined tree, with what is read laid on it')":refs/heads/<your branch>
```

   From then on your branch stands on the joined tree, and your next work goes on top of it. r710a-sync takes `8a6c809e28..<that commit>^2`, which is your series in one line.
6. **Read by its differences alone**: your reader asks `git range-diff` for what the laying changed, and says yes to that. What was read is not read again.

## Where it stands

**`7a5a5203c597bfbd3390f43324dd34b9936958b2`** on rust-work/r710a-sync, 1 January, 10:25 UTC: the second tree, its kept answers and pictures alone in the last commit. Its runs, started at 10:26 UTC: *Checks* 53125478574, Android 53125480558,
the switch's trial with 2.1.0 53125482455, a night of five hours on Windows with a large library 53125505525. **The next round is laid on it**, and holds what is below with a reader's yes and is not in it: rows 22, 29, 31, 32, 34, B1695, B1675, B1676, B1678, improve-a's, and what
is found from now on. Reviewer A read what r710a-sync settled by hand, against both sides of each: yes (10:28 UTC).

**That commit cannot go green** (11:06 UTC), by three laws of `neue-lanes` alone, mended in `437e493922` on top of it: tests, and nothing of the app. Everything else asked of it so far is green: 407 lanes with 71,724
cases and none differing, format, the whole lint, and every crate but the pages and the lanes. *Checks* goes on to its end for what it still says; the next round begins with these mends. (One test of `neue-runs`,
`whole_crews_run_as_kotlin_ran_them`, fell for the lead on the commit before the kept answers; on `7a5a5203c5` it passes, 70 s.)

## Who, in the order they are joined

| | Owner | What is to be laid | The laying is read by |
| --- | --- | --- | --- |
| 1 | hunt/duel | `998a2132ae` `73942e70f6` `85ee7a8373` `3b46e4c2ba` `a177be3147` `91c7a6aa6d` `b312406a26` `7071d22f32` `cc40ae211a` `6b1c0f484c` `d89d466bd2` `2bb2338d4b` `006197aa52` `01d15dff6f` `76854f2761` `dd482de588` `621c7ce1fe` `c1ad2a038d` | Reviewer C |
| 2 | hunt/ai | `ffe22c4683` `1f38cdb813` `43324943ce` `c11fb31e51` `e4efc5f7e7` `9b7bf75724` `836c1521a3` `22aa2041af` `37534186ed` `ac70b58d7d` `ffe92e59db` `13b56efaa6` `6b4eeb8e66` `9ba4a02a9e` `1624fb6242` `847ec30c3a` `becfaf32a4` `7ae1b94f72` `93a16179cc` `73d24d94a2` `8db3ccbcc1` `4e9169c290` `8d72940cee` `3a21b5ed81` `01eebc7845` `871f51407d` `72bae6c3c9` `2490d3708d` `d45678fb88` | Reviewer B |
| 3 | r67c | `f68a5f5850` `1a85168123` `6d22e733bb` `5e9b393c6a` `d8e23f5d7c` `cf9468d0b5` `b1bbbde79c` `e99a828dec` `488ec35e02` `32f91efd07` `87cf0896dd` `b499f4caad` `48de9d7a5f` `20460ba750` `72fdc6db7a` | Reviewer B |
| 4 | improve/a | `6a2d56e287` `3cf1b0e052` `540cbd2cc7` `330a6ea8c4` `410953d65e` `58f0092e94` `51f0bf4dc3` `8575485c71` `b9a943e7ae` `5f644f3111` | Reviewer B |
| 5 | r68a | `a89befdf0f` `d3b4dec9d9` `cf61a4e7ec` `03a254ab9f` `df1f0a32ac` `4560e231d9` `fcb8bf608a` `46740cf261` `58f0ad6f59` | Reviewer B |
| 6 | release-prep/security | `12cfcb8a5a` `459273b715` `99fd244554` `a6cd01a364` `8ddc662a22` `45bf6ab0a0` `b6af94f5a1` `a06c0ea105` `546b1fe2ea` `de37fc98f2` `ee2572b869` `add28074b6` `d95c29ffe9` | Reviewer C |
| 7 | r64b | `e74d7ba9dc` `3011bc4a74` `b589b29bec` `b4b3dc998b` `034beeab8b` `279946781d` `64b08cef15` `f9dce22bed` `12ffebf6a4` `e3f96a3f09` `f9caf6c8d8` | Reviewer B |
| 8 | r62-book | `2af02d9f1b` `e7fe18c241` `ecd8124a75` `13a91c71d4` `a088b4d047` `2bdeff3fb8` `9304022513` `3be93ac7fa` `ba06b58abb` `26e18531ee` `fc7f08736f` `45d544d279` `4910d91226` `0ab84eaba5` | Reviewer A |
| 9 | r67b-apps | `90df500c94` `fe61d32ee3` `3b08a7ce14` `af6de10eee` `1ada2b10fd` `7e248bea84` `c7a06236d4` `50fdf75279` `1064725c9d` `4683a861fe` `09e50c59e0` `65428acaf2` `aaef570c33` `9de54138da` | Reviewer A |
| 10 | hunt/platform | `2ef789125e` `2dd72ee43c` `3d55a9a312` `3cce4867be` `2e9265f66c` `125d7079eb` `d2051f2c52` `507b817d86` `cd204999d2` `4310d0c524` `fc6b40626b` `0643843a4e` `6d2b6ae13c` `8998ac2775` `e4de0e195b` `1aa7c99a1a` `a5656a4141` `a6fb90862b` `dd98ea6bd6` `c6558d64e3` `7e27522dc1` `1b6a320473` `d0b487e372` `81c1abb7c8` `fa5f09676f` `096c8e68b5` `5c0197d5ca` `c6f6ed3169` `c61c7665e6` | Reviewer A |
| 11 | r712 | `d856f8e1a3` `78fff00ec4` `c44e7796b6` `3e48db2a68` `ed4ed474a7` `936d2f0aa5` `fff305f4b8` `4503225bdb` `8474ebc614` `c97878c21a` `626116aa6f` `1b31d32d61` `d32fba9536` `c1c43742dd` | Reviewer C |
| 12 | r713 | `2c29c7d3e4` `2797dc5bd7` `64593c41cc` `7baefb22c9` `861a60a2ec` `35345676c2` `6da480a95d` `4bbe4feeac` `b16b945ae2` `b800f6e7e8` `ebe7296c3d` `4e823300e4` `53dfa6955d` `8a39e47016` `2da14ba43c` `fc3331eb88` `30a3a7d974` `d5836a2c7d` | Reviewer C |
| 13 | r78a | `82f4376480` `cad96e0f57` `66297acb25` `d5421f02e2` | Reviewer A |
| 14 | r76b | `6fab101763` `1f6e9e881e` `6787684375` `8565a986b7` `250d782dc5` `728e957d27` | Reviewer C |
| 15 | hunt/pages | `56eb3b06cf` `861fe6b8f0` `db3dbaf3ed` `c60a36fd5a` `31315bbb7c` `84dce3afd2` `cef5e76700` `5ee2b3a50c` `57c2734717` | Reviewer A |
| 16 | r72a-decks | `2a9c909827` `7d64fd8bf6` `08591ba1b4` `1418325f4e` `8ba9e4b4ea` `8413a0a895` `8dde354278` `f18524f9dd` `534e494ec0` `ad531cca40` `77860390f5` `f5c31e25ae` | Reviewer A |
| 17 | usability | `0c8b85eeb4` `73ef5ae441` `8506c5527f` `d35b5fe5d5` `b9af0d7db9` `fbc98bd378` `e8f6c266e1` `63f4ec7c2e` `87d75cb4f7` `25da657318` `c18435f61b` `c5ab6e6757` `35123d13c1` `538786fb0a` `14f5cf2977` `d94bd30164` `184d8f90d8` `02ed336058` `753208ebcf` `73520bc281` `027c8590b5` `c04bf78e88` `9d5a3eabd8` `a9a6d81e89` `50cc0f76a0` `c262604576` `7f5b406c8d` `98cb1b4486` `12549395c0` `cde9d78591` `f720b7d73f` `dc7671ba0b` `e479ee7813` `d1d3520b9c` `2c3d0bc9fa` | Critic A |
| 18 | release-prep/installs, by r710a-sync | `handoff/release-prep-installs/scanner-and-kept-installer-on-the-second-tree.patch` on that branch, with `git am`: five commits (B1652, B1659, one file at a time on Windows in the first copy, `tools/release/there-and-back.py`), once `eec7fa765f` is read | Reviewer C |
| 19 | the lead, by r710a-sync | `docs/rust/handoff/lead-joined.patch` at any time, read: three commits (what the public lists know of the libraries is said in a release's trial, no *Start* job where nothing was built, AUTONOMY.md, K.md and the operator's page with today's rules, and the release check reading a sentence rightly); `lead-bad-line.patch` once r712's commits are in and Firefox and WebKit have walked `bad-line.sh` on a branch. Both with `git am` | Reviewer C: yes |
| 20 | release-prep/security, after its laying | `fdb4275fa2` with `4df808282a` (B1651, B1658, only together; kai sees the words first), `5eaff43b46` with `cb3db2dcec` (no-keys.py), `d09ba5b346` `01caf040bd` (made-up names and a number), `d25c2db6c2` `a5b2d4a4d0` (zbus 5.19.3, for Linux); then the lead's `lead-no-keys.patch` with `git am` | Critic A: yes to the first four; Reviewer C: yes to the others and to the patch |
| 21 | hunt/ai, after its laying | `87652b8731` (B1664) | Reviewer A: yes |
| 22 | hunt/ai, after 21 | `b2b8ff8eb3` (B1668) `e9db677f39` (an answer its provider stopped is not said to be whole) `2890dccbcc` (a run is reported once) `e8e99f7c20` `a5ef1b960c` (the middle of an answer, eight nights as installed) `db177a8c57` (a kept answer, with the others, last) | Critic A reads. **Critic A, 10:27 UTC: yes** to `87652b8731`, `b2b8ff8eb3`, `e9db677f39` with `db177a8c57`, `e8e99f7c20`, `a5ef1b960c`, `2890dccbcc` with `2dbd97e748`, `bc0db68fce`, `749d597eb8`, `9f26fe8332` only with `e8e949efc7`. `794feef20e` (B1685): reviewer B's yes, 10:59 UTC, with all up to `e8e949efc7` |
| 23 | release-prep/security, after 20 | `aaed1b1ddd` | Reviewer B: yes |
| 24 | hunt/platform, after its laying | `c2bcde99c2` (a guest's page and B1647: wanted with the laying itself), `8978815d1b` (B1605), `f33d6b1d5a` (B1606), `7466c0865f` (B1607), `d2183e29c3` (B1608); `fd17e76834` on top of them; `dd0aaee042` (B1673) | Reviewer A: yes to the first six; hunt/pages: yes to `dd0aaee042` |
| 38 | hunt/platform, for the next round | `6978b1465a` (B1672, Android's half), `1b8684daaf` (the law of rest: with `fd17e76834` laid, 7 waits for `sound.rs` and not 6); B1711 to B1716 as they come. **Not** `5d25cfb324` and `7a1ab9c544`, which belong to the sync's merge | hunt/pages reads the first ; `8d9a0f7bc7` (B1711 to B1716, written 11:15 UTC, its tests going) |
| 39 | r62-book, for the next round | `61a19d9b81` (an undo puts a chapter back with what a newer app wrote in it), `0c4365d2c1` (its page and test on a person's own words); B1707's mend as it comes | Reviewer A: yes to the two |
| 40 | r67c, for the next round | `3877286c83`, `4679092e99` (B1683, once kai has seen it), `ea40bb36b8` and `eced9943e1` (the help page of a night) | Reviewer B: yes |
| 41 | rel-installs, for the next round | `74a000201f` (B1710); it lies on the week's commit, and here `sync/tests.rs` alone clashes | hunt/platform, 11:15 UTC: not yet, two forced ends one after the other bring it back |
| 42 | hunt/ai, for the next round, with row 22 | `f2a3b1619e` (with `bc0db68fce`, B1686), `0c7dbcc5b6` (the last of B1687), `a515a57be3` (new cases for the lanes of the wire and the programs), `fa786e7ba3` (B1727); its kept answers `f7dc357aa1` are made anew last | Reviewer B: yes up to `e8e949efc7`; the last two not read yet |
| 25 | r78a, after its laying | `c987eedd1d` `d102713ab7` (B1592, a phone's upright photograph), `d847bde970` `9967c19630` (B1665, a small file on this device alone), `6666ad1a64` (a test that fell 2 times of 8 over two entries of one millisecond), `9a0ab1053f` (the walk's made-up HEIC without padding) | hunt/pages: yes |
| 26 | r62-book, after its laying | `2bd7c78c5b` (B1681) `c54b3cc865` (its measure), `ac8d22aa03` (B1680), `2d63ac228e` (B1682) | Reviewer A: yes; an Undo that puts a chapter back without what a newer app wrote in it goes back to them, no worse than before |
| 27 | improve/a, after its laying | `6a19490b8f` (goes with the series itself), `4d567f946e`, `810487dbad` (no source holds a character nobody sees), `fe08a85d86` (the window is not painted again where no card leans otherwise) | Critic A reads. **Critic A, 10:27 UTC: yes** to `c707bb90f0`, `737495025a`, `a14c988934`, `9bb1e93571`, `2ecfdbab73`, `5c65339049`, `338644ebc4`, `9760857b68` with `04dae2a8f3`, `c8f9898bae` with `76220e4167`; and, 11:16 UTC, to `4d47ce9245` (*Test hand* beside the deck) with `4f7b541333` (B1708: every road that deals asks in one place, and Undo brings the match back), only together; reviewer C reads them; to come: one test made sharper, and a note in place of the question after a first game alone. kai sees 103, 106, 56 and the sentence at the table first |
| 28 | r712, after its laying | `5d0955d79a`, `4260da3605` (B1669), `1b1116c078` (no microphone is named at the Lounge). `spotlight.rs` clashes: the tree's side stays, with `v` handed to `footer` | Reviewer C: yes; run 53116478622: Chromium and Firefox whole, in WebKit one step of the walk typed a name before its field stood. Walked over a bad line in Chromium, Firefox and WebKit at 33a25d8f2d: whole in all three (run 53121970491) |
| 29 | hunt/duel, whole, **for the next round** (it moves fourteen lanes) | `1a3c9c6329`..`d56910f047`, laid on d4ece7d642 there: B1653 to B1657, B1670 (`530d9fe986`), B1684 (`22351db2e3`), old duels there and back; then B1703 (`1605af3f0d`), and B1709, B1698, B1705 as they come, all under PAIRING 3 | Reviewer C: yes to all of it, up to `d56910f047`, and to `1605af3f0d`; B1709 is read once pushed |
| 30 | The pages for whoever builds after the switch (CLAUDE.md, docs/areas, docs/rust/start) | `docs/rust/handoff/the-pages-after-the-switch.patch`, `git apply` from the root; tried on d4ece7d642 | The lead: yes |
| 31 | r76b | `530db724ad` (the rest of LATER 24: on a Mac only what changed is painted): in the tree already, as `b14f8afff4`. **For the next round**: `c0003f6b8a` (B1699: what glides is drawn no oftener than the screen shows) | Reviewer C: yes to the first; the second is not read yet |
| 32 | r72a-decks, for the next round | `2bc1c48117` (B1679, a video's large cards), `ed703c6b4b` (LATER 82's other half: a show and an export ask for the originals first); then `docs/rust/handoff/cover-stays-here.patch` at `7d9370cebf` (B1677), after usability's covers; reviewer A: yes | hunt/pages: yes to both, by reading. A talk with a card the pool does not know waits ten seconds at each render (told to r72a-decks, no reason to wait) |
| 33 | r713, in this round if its yes is there in time | `bc0601b18a` (B1697) | Reviewer A: yes |
| 34 | r64b-studying, for the next round | `7912065659` (B1696); `2fef28f1d5`, `2c0d1a92b9` (B1663, once kai has seen it), with B1660 to B1662 before them where they are not in yet; then `5603c44f40` (B1706) and `b3ceb66dc3` (a review that stood open is asked again) | Reviewer B: yes up to `49a3d44e5c`, reads the last two |
| 35 | r78a, for the next round | `a0e9fa2adc`, `05ab547f28` (B1674), `0dd9a7c94e` (B1665 knows its deck by the name it has now), `5e3fdc633c` (the walk), `bf9b7de83c` (an app ended between the write and the rename, and five small mistakes) , `ef9ba3da5c` (the walk waits for a new process's window). On the second tree by its own hand already, from `13c96dedf0` to `ef9ba3da5c` | hunt/pages reads; run 53125599294 is at `5e3fdc633c`: its tablet fell by the walk (Android dropped a press 0.7 s before the window was focused), and is asked once more at `ef9ba3da5c` |
| 36 | r67b-apps, for the next round | `21e0f72bb1` (B1678), `46df49b1e0` (B1675, B1676, B1701, B1702); `df4825a6d7` (an older build is given a duel that reads, and a deck's day), `3d596d813f` (B1717, B1718). **Not** `d976adfe8f`, which is B1701 for the week's version alone, nor the merge `f983ffb09f` that keeps it | Reviewer A: yes to all four, and to `d976adfe8f` for a 1.90.4 |
| 37 | usability, for the next round | `3f11a7d698`, `d4d5eef460`, `040b69e97d`, and `9567c03d93` where it is not in yet | Critic A: yes; kai sees laid-tree-mends.md first (TO-SHOW 14) |

**Together or not at all:** `a06c0ea105` with `546b1fe2ea`; `8ba9e4b4ea` with `8413a0a895` and `8dde354278`; `7d64fd8bf6` and `08591ba1b4` with `1418325f4e`; `540cbd2cc7` with `93ab7e5325`; `58f0092e94` with `51f0bf4dc3`; `25da657318` with `c18435f61b`, `c5ab6e6757` and `35123d13c1`; `1aa7c99a1a` with `a5656a4141`; `53dfa6955d` with `4e823300e4`; `65428acaf2` with `aaef570c33`; `a6fb90862b` with `dd98ea6bd6` and `c6558d64e3`; `f68a5f5850` with `1a85168123`; `a89befdf0f` with `d3b4dec9d9`; `df1f0a32ac` with `4560e231d9`; `f18524f9dd`, `534e494ec0`, `ad531cca40`, `77860390f5` in that order.

**Left out on purpose:** the sync's merge (hunt/platform, last of all, once no Kotlin app syncs) and what leans on it (`49badce110`, `a64008bb24`, the line of `3cce4867be` in `sync_engine.rs`); the trial of a shared folder (r68a's `f252ed4727` and what stands on it); every paused redesign on `usability/practice` and `improve/a` that has no yes; whatever NEXT.md says waits for kai to see it.
