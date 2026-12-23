# The site goes up as one commit (entry 48)

**Now**, read off Kotlin's `SitePublisher`. The page and the mark's five files each go up through GitHub's contents call, one commit a file. A first publish is six commits, so six builds
of the site. Two things follow besides the waiting:
- If the third file fails, the page is up and its icon and a previewer's picture are not. The app says it failed, and the page is public all the same.
- The app reads whose file stands there when the dialog opens. Each write then reads the file's hash again and writes over whatever it finds, so a file somebody changed while the
  dialog was open is replaced without a word.

The Rust app cannot publish yet: R7.10b builds that. This gives it the way to do it, and Kotlin stays as it is.

**What will happen.** `site/site_commit.rs`, Rust's own and pure: it says the next call to make, is given the answer, and says the next one, until the site is up or a sentence says why not.
Nothing in it reaches the network, and it never holds the token.
1. Read the branch's tip, its tree, and the names and hashes at the root.
2. Leave out every file that stands there already as it would be written. **If none is left, nothing is written.**
3. If a file that would be replaced is not this app's and was not among those the person said yes to, stop and name it.
4. Send each file's bytes, then one tree, one commit, and move the branch to it, never by force.
5. If the branch moved in between, begin again from 1, three times at most. Bytes already sent are not sent again.

A publish seen from outside is either whole or has not happened: until the branch moves, everything sent hangs on nothing. An answer lost on the last call is safe too: pressed again, step 2 finds
everything there.

**A repository with nothing in it** has no tip to build on, and GitHub refuses the calls of 4 there. The page goes up by the contents call, as now, and the icons in one commit after it: two, for six.

**Kept as it is:** only the person's click begins it (`site_law` gains this file's name and nothing of Ai's), the token's scope (Contents, read and write, covers all of these calls), and
the words for GitHub's refusals.

**Proof.** A made-up GitHub in the test, which keeps blobs, trees, commits and a branch, and counts a build each time the branch moves. Builds for a first publish, for the page alone, and for the
same page again, now and after. Every call failed in turn: the branch must not have moved. The branch moved by another at each step: their file must still be there. The hashes are held to git's own.

**What it cannot show:** that GitHub answers as the made-up one does. No token is here, and none should be. The first real publish from Rust is that test, and it is kai's click.

**Lanes that move.** None.
