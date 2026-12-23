# The site goes up as one commit (entry 48)

**Why.** So that a publish is whole or has not happened, and nobody's file is replaced without a word. That it saves builds matters less: only a first publish has six, an update is one already.

**Now**, read off Kotlin's `SitePublisher`. The page and the mark's five files each go up through GitHub's contents call, one commit a file. A first publish is six commits, so six builds
of the site. Two things follow besides the waiting:
- If the third file fails, the page is up and its icon and a previewer's picture are not. The app says it failed, and the page is public all the same.
- The app reads whose file stands there when the dialog opens. Each write then reads the file's hash again and writes over whatever it finds, so a file somebody changed while the
  dialog was open is replaced without a word.

The Rust app cannot publish yet: R7.10b builds that. This gives it the way to do it, and Kotlin stays as it is.

**What happens now.** `site/site_commit.rs`, Rust's own and pure: it says the next call to make, is given the answer, and says the next one, until the site is up or a sentence says why not.
Nothing in it reaches the network, and it never holds the token.
1. Read the branch's tip, its tree, and the names and hashes at the root.
2. Leave out every file that stands there already as it would be written. **If none is left, nothing is written.**
3. If a file that would be replaced is not this app's and is not the one the person was shown and said yes to, by its hash, stop and name it.
4. Send each file's bytes, then one tree, one commit, and move the branch to it, never by force.
5. If the branch moved in between, begin again from 1, three times at most. Bytes already sent are not sent again.

A publish seen from outside is either whole or has not happened: until the branch moves, everything sent hangs on nothing. An answer lost on the last call is safe too: pressed again, step 2 finds
everything there, writes nothing, and still hands back each file's hash, so the app goes on knowing them as its own.

**Taking the guide down** is the same, with the placeholder for the page. A page somebody else put there stays.

**A repository with nothing in it** has no tip to build on, and GitHub refuses the calls of 4 there. The page goes up by the contents call, as now, and the icons in one commit after it: two, for six.

**Kept as it is:** only the person's click begins it (`site_law` gains this file's name and nothing of Ai's), the token's scope (Contents, read and write, covers all of these calls), and
the words for GitHub's refusals.

**Owed by R7.10b**, which holds the network: make each call; write down the hashes that `Move` carries before making its call, beside any already there, and hand them over as `may_be_up` until a publish ends in `Up`; then keep `Up`'s hashes in `SiteState.written` and drop the others; ask the person about what `site_commit::foreign` gives, and hand back that, hashes and all, as their yes.

**Proof** (`neue-core/tests/site_commit.rs`; ten faults planted by hand, all caught). A made-up GitHub in the test, which keeps blobs, trees, commits and a branch, and counts a build each time the branch moves. Builds for a first publish: 1, for six. For the page alone: 1. For the
same page again: none. With each call failing in turn, the branch has not moved. The branch moved by another at each step: their file must still be there. The hashes are held to git's own.

**What it cannot show:** that GitHub answers as the made-up one does. No token is here, and none should be. The first real publish from Rust is that test, and it is kai's click.

**Lanes that move.** None.
