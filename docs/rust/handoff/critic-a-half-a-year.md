# Somebody comes back after half a year (critic A, 1 January)

Read at `d49a42b309`, on top of [three months](critic-a-three-months.md), which was pressed in the window. What is new here is what three months did not show: **what begins by itself, and who pays for it**. No clock was turned and no window opened this time.

## What they see first

The deck they had last: the one they chose for the start, else the one saved last. That is right, and half of "where was everything". Beside it *Update…*. New cards and the new list come by themselves within a minute or so; what changed by them in their deck nobody says yet (B1870, B1871 and B1873 stand ready and are not in the tip).

| What is old | What happens | Judged |
|---|---|---|
| The card list, the banlist | Fetched at the start | Right. "3 cards of your deck are over the new list" is the one sentence still missing, as at three months |
| Five versions behind | One *Update…*, a backup before it, every version's notes in it | Right |
| The event of the summer | It is *the* event still; B1870 takes its day from the lists | Right once it is in. "How did it go?" stays a should |
| The site's token | Said at the next *Publish*, with what to do | Right: nothing of it runs by itself |
| Google's sign-in for sync | Google lets one go that was not used for six months. B1872 says it, once | Right once it is in |
| Ai's key, a plan's sign-in | Said at the first question, and the schedules fail each by itself | The first is right; the second, see below |
| The other device went on | At the first sync this one takes what is new; a deck changed on both is there twice, one with the other's name | Right |
| A duel half done | It lies on the page as it was | Right |
| A seminar half done | Taken up from its working copy at the start | Right |

## Must: what costs, and begins by itself

With Ai on, this begins **within a minute of the app being opened**, with nobody asked, however long it was closed:

- **every schedule that is due, each once, all of them in the same minute** (`schedule_runs.rs`: a run missed while the app was closed is made up for at the next open);
- a Heavy Swarm campaign that was running (`Campaigns::restore`);
- a crew the app was closed under, for a night until its budget is used (`crews.reopen`);
- the study of a course (`courses.reopen`).

After a night, or a weekend, that is what one wants. After half a year it is a bill, or a plan's week, for questions of last summer about a deck one may not play any more, while the person only wanted to look something up. Each keeps to its own budget, so it has an end; but nobody is told before it begins. By the same rule in Kotlin 1.90.3 does it too; I did not run it.

**Right**: if the app was last open more than **14 days** ago, none of these four begins. Instead one sentence stands until it is answered:

> **You were away for 184 days.** Waiting to go on: 3 schedules, and a study of "Lantern Parade". They use your Anthropic account.
> *Go on* · *Leave them paused*

- *Leave them paused* pauses each the way the person would, so that each can be let go on by itself where it stands now.
- Asked once for all of them, not once for each. Nothing said where there is none.
- Who is away for a weekend, or two weeks of holiday, notices nothing of it.
- The time the app was last open is known already, by its log or `backups/last-version.txt`'s neighbours; a clock that was wrong (a day to come, or 1970) counts as not away.
- Kept running at the desk by *Keep Neue running*, the app was open all the time, and the question does not come. That is right.

## Should

- A schedule whose connection is refused fails at each of its times, and writes that in the log alone. After the second time: paused, and said, "The schedule “What is new in the field” has stopped: Anthropic does not accept the key." *Fix the connection*.
- A schedule about a deck that is gone is the same case.

## Where everything is

For that the page *Something is wrong* (B1913) and the road to the help (B1912) are the answer, and the index names each page with a line of what it is for. I would add nothing.
