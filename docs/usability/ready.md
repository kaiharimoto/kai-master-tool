# Redesigns that are ready, to choose from

Thirteen changes to how Neue is used, each built in the Rust app and each a commit that can be taken by itself (but 14, which needs 10), and one that is only drawn. None is in the app yet. They wait for the
first day after the switch, and for kai's word. Kotlin's app gets none of them. Nothing stored is new in any of them, so taking one out again loses nothing.

**Who tried them.** *Strangers* are agents given only the picture of the screen, a hand to click and type with, and a goal in a player's words. They show where words
mislead. They are no count of people, and a real player may do otherwise. A *press* is a click, a tap, a key with a meaning, or a name typed. The cards in every picture are made up.

**What nobody new has met yet.** Seven of them (1, 2, 3 and 8 to 11) were tried as they stood on 23 and 24 December, and were laid again since on today's app. The counts below are from
the versions tried. On
26 December, after the changes below, **one stranger used 1, 2, 3 and 10 on a phone, all eleven being in it, from nothing to a played hand: 27 presses, one wrong turn, and it never stopped**
([what happened](#the-strangers-on-the-phone)). A second did the same with the phone lying down in 44, and set up a duel for two on it; a third planned a matchup with 11 in 47. None of the three stopped.

**Critic A tried all eleven together** on 26 December, at a desk and on a phone, knowing the app: 1 to 7 were ready, 1 and 4 with a small change, 6 and 7 as far as they went without a
key and without sending anything; 8 and 9 were ready with a change; 10 and 11 were not. **What was named to change is changed**, in the commits below, and critic A has since said yes to all six. The record is
`docs/improve/eleven-redesigns.md` on `improve/a-critic`.

They stand in the order I would take them: most given for least changed first.

| | What | Before | Now | kai is asked |
| --- | --- | ---: | ---: | --- |
| 1 | [Another test hand](#1-another-test-hand) | 25 for four hands | 6 | nothing |
| 2 | [Paste a deck](#2-paste-a-deck) | 22, gave up | 4 | nothing |
| 3 | [The setup in three steps](#3-the-setup-in-three-steps) | 11 steps | 3 | two small things |
| 4 | [An event, on one page](#4-an-event-on-one-page) | 199 | 126 | nothing |
| 5 | [New duel asks who you play, and the app is one](#5-new-duel-asks-who-you-play-and-the-app-is-one) | 16 | 7 | **whether to offer it yet** |
| 6 | [Ai set up by who you are](#6-ai-set-up-by-who-you-are) | 57 | 13 | nothing |
| 7 | [A guide by hand, and to a friend](#7-a-guide-by-hand-and-to-a-friend) | 49 | 27 | nothing |
| 8 | [The index says what each page is for](#8-the-index-says-what-each-page-is-for) | a guess | read | the words |
| 9 | [An empty deck says what it is](#9-an-empty-deck-says-what-it-is) | "1 issue" | "Needs 40 more" | nothing |
| 10 | [The whole hand on a phone](#10-the-whole-hand-on-a-phone) | cut at the foot | whole | nothing |
| 11 | [The siding page keeps still](#11-the-siding-page-keeps-still) | the deck jumps | it stays | nothing |
| 12 | [The pool says which cards are not legal](#12-the-pool-says-which-cards-are-not-legal) | 92 to a legal deck | not built | whether to build it |
| 13 | [The card's name where one asks what it can do](#13-the-cards-name-where-one-asks-what-it-can-do) | 3 | 1 | nothing |
| 14 | [A duel for two on a phone lying down](#14-a-duel-for-two-on-a-phone-lying-down) | a card in the hand 28 wide | 41 | **which of three** |

**I would take the first four together, on the first day**: they are what a player does most, they were tried most, and together they move the fewest things under a hand that
knows the app. Then the fifth, once kai has answered its question.

**What it costs to take one in.** All of them lie on the base c5d547556, each by itself, but 14, which lies on 10. The base passes every one of Kotlin's kept pictures and scripts that I ran, so each picture named below as
moved is moved by that redesign, on purpose. Taking it means drawing those pictures afresh from the Rust app, or letting them go.

### The commits, and how they join

One commit each, in the order I would join them. Tried in this order on the base, two places clash and one more needs four lines; the whole is at this branch's tip.

| | Commit | What it says | Clashes |
| --- | --- | --- | --- |
| 1 | 56959d8e7 | Deal another test hand in one press, and keep the ones before it | |
| 2 | 04666387b | Paste a deck | |
| 3 | 07311d85d | The setup in three steps | with 2, in `neue-pages/src/start.rs`: the third step offers the paste. Four lines in `imports.rs` go with it |
| 4 | 20f10fa4d | An event, on one page | |
| 5 | b048ae6cb | New duel asks who you play | |
| 6 | 475c4f743 | Ai set up by who you are | |
| 7 | ed3a56804 | A guide by hand | |
| 8 | 5a66fbce0 | The index says what each page is for | |
| 9 | 4567ba75b | An empty deck says what it is | |
| 10 | 655559218 | The whole hand on a phone | |
| 11 | 561a19b90 | The siding page keeps still | |
| 13 | d127afc10 | The card's name where one asks what it can do | with 5, in `neue-pages/tests/duel_page.rs` alone: both add a test in one place; keep both |
| 14 | 46a151f1a | A duel for two on a phone lying down | none, but it needs 10 |

For any place that clashes, the file at this branch's tip is the two together. Any other two of them join without a word.

## 1. Another test hand

"Show me how this deck opens. Again. Again." Nothing on the table dealt another hand. *New hand* stands in the bar now, with *Previous hand* and *Next hand* beside
it: each is as it was left. It is dealt from the deck as the Builder has it at that moment.

| | Before | Now |
| --- | ---: | ---: |
| Four hands, a stranger | 25 | 6 |
| Each hand after the first | 3 | 1 |

![A test hand, with the hands before it](pictures/ready-hand.png)

- **Tried by** three strangers at a desk and three on a phone, and one before. The first who had *New hand* gave up going back to a hand, because the way back was a note that went away: that is why
  the two words stand in the bar. The two after went back without a wrong turn.
- **For someone who knows the app:** at a table for one *New duel* moves one word to the right. On a phone it is under *Table*.
- **Since critic A:** on a phone lying down the two words stand in the row of *New hand*, where they were inside *Table…*.
- **Needs from kai:** nothing.
- **To take it in:** 6 files, about 125 lines. **Kept pictures it moves:** 7: a table for one, the questions asked at one, and the empty Duel page of a phone.
- Commit 56959d8e7. [More](test-hand.md)

## 2. Paste a deck

A friend's deck comes as a code in a chat, and the app has no way in for it at a desk. *Import* offers *Open a deck file…* or *Paste a deck*, and Ctrl V on the Builder and on
Decks does the same. It reads a code, a deck file's lines, or a list of names with counts, and says which lines name no card. It works on Android too.

| | Before | Now |
| --- | ---: | ---: |
| A friend's code in, at a desk | 22, gave up | 4 |
| The same on a phone | 20, gave up | 4 |

![Import, with a file or what was copied](pictures/ready-paste.png)

- **Tried by** three strangers at a desk and three on a phone, all of whom got their deck in.
- **Known, and not mended:** a name with a letter wrong is taken for the card it is nearest to, and nothing says so; the note of the names not found goes after some seconds.
- **For someone who knows the app:** a file is one press further by the mouse. Ctrl O still opens the file window at once.
- **Needs from kai:** nothing.
- **To take it in:** 11 files, about 300 lines, one of them Android's. **Kept pictures it moves:** 1: a phone's *More…*.
- Commit 04666387b. [More](first-deck.md)

## 3. The setup in three steps

Eleven steps stand before the first card, and most are about things nobody has met yet. Someone new is asked three: light or dark, what they play, and a first deck.
Settings offers all the others, and someone who updates is told of a new step as before.

| | Before | Now |
| --- | ---: | ---: |
| Steps before the first card, desk | 11 | 3 |
| The same on a phone | 7 | 3 |

![The third of three steps](pictures/ready-setup.png)

- **Tried by** six strangers, at a desk and on a phone upright and lying down. None got stuck in it.
- **For someone who knows the app:** nothing, but that a step in the list can be pressed, Enter goes on, and *Next* no longer moves about.
- **Needs from kai:** (a) nobody new is asked about the two gigabytes of pictures any more, so they are not fetched until *Settings* is told to: I recommend that;
  (b) the first step says *Light* and *Dark*, as Settings does, where it said *Paper* and *Ink*.
- **To take it in:** 2 files, about 100 lines. **Kept pictures it moves:** 15: every step of the setup.
- Commit 07311d85d. [More](first-deck.md)

## 4. An event, on one page

"A regional in three weeks. What are my chances, and what do I practise?" The decks one expects are typed where the event is, a name and a share each, with no trip to
Format and no deck lists. The judge's list says whether the deck is legal that day. A round logged wrongly is mended by pressing it, and the page says what the
record still asks for: "Win 4 of the 5 left for Top 8."

| The whole event, a stranger each | Before | Now |
| --- | ---: | ---: |
| Desk | 199 | 126 |
| Phone | 242 | 149 |
| Of that, who one expects and one's chances (desk, phone) | 69, 73 | 16, 18 |

![Plan, before and now](pictures/ready-event.png)

- **Tried by** four strangers for the whole week, two before and two after, and two earlier ones for the field alone. Both who had it as it is would have quit at the field;
  neither who had the redesign would.
- **Since critic A:** on a phone a deck's whole name is in sight, and Players says "How many are expected" where a grey 64 read as filled in.
- **Known, and not mended:** "Count long matches as losses" is cut on the narrowest phone.
- **For someone who knows the app:** a web made on Format can still be chosen, and nothing is lost of it.
- **Needs from kai:** nothing.
- **To take it in:** 15 files, about 570 lines. **Kept pictures it moves:** 23: Prep's five tabs; and Kotlin's scripts for Prep (31 of 31) and Format (20 of 28), whose words it changes.
- Commit 20f10fa4d. [The week](event-week.md), [the field](event-field.md)

## 5. New duel asks who you play, and the app is one

New duel asks first: a test hand, both sides, the app, or a friend. *The app* sits down across from you, hides its hand, takes its own turns slowly enough to follow, and says
beforehand how much of its deck it can play. Where that is next to nothing it takes a plain deck of Normal Monsters, made from your own card pool.

| | Before | Now |
| --- | ---: | ---: |
| Until the app is playing, desk | 16 | 7 |
| The same on a phone | 23 | 7 |

![New duel, with the app chosen](pictures/ready-duel.png)

- **Tried by** four strangers: two before (one nearly gave up), one after on a phone, one after at a desk. "Again tomorrow?" went from "not against the program" to "probably one more",
  and then to "not against this opponent", because it plays weakly.
- **For someone who knows the app:** hosting a table or joining one is a press further, under *A friend*. The last choice is remembered.
- **Needs from kai, and this is the one real question here: may the app be offered as an opponent before it can play a modern deck?** It only uses cards whose effects have been written.
  I recommend yes, because it says so beforehand and the plain deck gives a newcomer a real first game. If not, the other three choices still stand without it.
- **To take it in:** 8 files, about 300 lines. **Kept pictures it moves:** 7: New duel, and the page for the app's own player.
- Commit b048ae6cb. [More](duel-against-the-app.md)

## 6. Ai set up by who you are

The setup asks "Which of these is you?", and each answer says what it costs, the free one first. After that, what a talk costs is said in money where it said "47k".

| | Before | Now, desk | Now, phone |
| --- | ---: | ---: | ---: |
| Ask it something, for nothing | 15 | 9 | 10 |
| The deck mended, and put back | 28 | 3 | 10 |
| What it costs | 14 | 1 | 20 |

| Before | Now |
| --- | --- |
| ![As it is](pictures/ai-guide-now.png) | ![Which of these is you?](pictures/ai-guide-after.png) |

- **Tried by** five strangers, one before and four after, two of them with the network off or dropping. **The answers came from a pretend Google on the test machine**, so nobody has tried this with a real key.
- **For someone who knows the app:** a model is chosen after the first connection, by *Another model…*, and not during it.
- **Needs from kai:** nothing to decide. A first real key, by kai or a friend, would say more than another stranger can.
- **To take it in:** 12 files, about 600 lines. **Kept pictures it moves:** 62: all that show Ai's panel, for "Cost…" stands in it, and its setup.
- Commit 475c4f743. [More](ai-and-guide.md)

## 7. A guide by hand, and to a friend

A deck with no guide offers *Write it myself* beside *Have Ai write it*. While editing, *+ Add a paragraph* and *+ Add a chapter* stand under what is there. *Share…* says
what each way is for: a file for any browser, a PDF, a link. Private notes stay out, and it says so.

| | Before | Now, desk | Now, phone |
| --- | ---: | ---: | ---: |
| A guide begun | 3 | 2 | 6 |
| A sentence changed, and now a paragraph added too | 10 | 12 | 23 |
| A private reminder | 27 | 9 | 3 |
| The guide to a friend | 9 | 4 | 6 |

Both are in the pictures above: *Publish…* and the refused chapter before, *No guide yet* and *Share the guide* now.

- **Tried by** three strangers, one before and two after.
- **For someone who knows the app:** *Publish…* is a press further, inside *Share…*.
- **Needs from kai:** nothing.
- **To take it in:** 9 files, about 460 lines. **Kept pictures it moves:** 77: all that show the guide's bar; and one of the kept scripts presses where *Edit* stood.
- Commit ed3a56804. [More](ai-and-guide.md)

## 8. The index says what each page is for

Out over the page, the index says a few quiet words after each name ("Play, or draw a practice hand"). A phone's *More…* says the same. The tabs of a phone lying down are names, where they were
numerals. *Duel* has *Shootout*'s place among a phone's tabs, as kai asked on 23 December, and *New deck*, *Import* and *Export* stand first in *More…*.

| | Before | Now |
| --- | ---: | ---: |
| Where an opening hand is, in the index | three of three wavered between Prep and Duel | two of two went to Duel, "because its description said so" |
| New deck on a phone | about twenty rows down | in sight |

![The index, before and now](pictures/ready-index.png)

![A phone's More, before and now](pictures/ready-more.png)

- **Tried by** three strangers before and four after. It saves no press; it takes the guess away. Two who used a phone's tabs, which have no such words, still tried
  Prep first and Duel second.
- **Since critic A:** lying down, a phone shows all seven pages, where Duel and Settings were out of sight. Two sentences that told little say more now: "Which cards make good opening hands" and
  "Charts and small programs of your own". *New deck* stands first in a desk's narrow *More…* too.
- **For someone who knows the app:** out over the page the index is 400 pixels wide where it was 232. Pinned beside the page it is as it was. On a phone Shootout is in *More…*.
- **Needs from kai:** a look at the eleven little sentences, which are in kai's app in my words.
- **To take it in:** 6 files, about 100 lines. **Kept pictures it moves:** 7: the index, and a phone's tabs and *More…*.
- Commit 5a66fbce0. [More](first-deck.md)

## 9. An empty deck says what it is

Each of the three empty boxes says its name and how a card gets there, and it is gone with the first card. A deck that is only short says "Needs 40 more" and not "1 issue". A new deck
says where the last one is kept, and what was searched for is cleared by a word.

![An empty deck](pictures/ready-empty.png)

- **Tried by** five strangers. Emptying the search letter by letter had cost one of them more than anything else.
- **Since critic A:** *Clear* stands at the end of the search's own line, so that nothing under it moves at the first letter.
- **For someone who knows the app:** a deck with 40 cards looks as it did.
- **Needs from kai:** nothing.
- **To take it in:** 5 files, about 70 lines. **Kept pictures it moves:** none.
- Commit 4567ba75b. [More](first-deck.md)

## 10. The whole hand on a phone

A hand was cut by the foot of the screen, and the pictures on it were too small to tell apart. On a phone the near hand stands whole, at a test hand and in a duel for two, and takes the room
that is left over. Lying down, a table for one has its words in one row, and the cards of the hand are about 50 wide where they were 30. At a desk nothing moves.

![A test hand on a phone](pictures/ready-phone-hand.png)

![The same lying down](pictures/ready-phone-lying.png)

- **Tried by:** two strangers named the fault, and critic A two more places of it: a duel for two, and a phone lying down. Both are mended. A stranger since saw all five cards of a hand upright and
  told them apart; each but the last has about a quarter of it under the next, and no name is on any.
- **Known, and not mended:** lying down in a duel for two the cards are as small as they were, too small to play with. That is [14](#14-a-duel-for-two-on-a-phone-lying-down).
- **Needs from kai:** nothing, but kai's own phone would say more than a window can.
- **To take it in:** 8 files, about 125 lines. **Kept pictures it moves:** 28: a phone's table, upright and lying down, for in a duel for two the field stands 8 dp higher.
- Commit 655559218. [More](phone.md)

## 11. The siding page keeps still

The deck moved down a row as the first card was sided, so the next click met another card, and again at the sixth card. Now the pictures of a plan stand in one row of one height: the first five
beside each other, and from the sixth on they overlap like a hand of cards. The deck stays where it is with twelve out and twelve in.

![Seven cards out, and the deck where it was](pictures/ready-siding.png)

- **Tried by:** one stranger, critic A and I each clicked the wrong card before. A stranger since took nine out and nine in, four or five taps from one look: all 22 quick taps hit, and no card tap moved the deck. It has a
  test, at a desk and on a phone.
- **What that stranger stumbled on:** "Siding as" with the wrong deck's name looked pressable and was not, which cost most: **it opens a list of your decks now**; "9 more out" reads as an order; the cards laid over one another are hard to tell apart where they are dimmed, and *List*
  names them.
- **Known, and not mended:** under *List* a plan is a row of words for each card, and still grows.
- **Needs from kai:** nothing.
- **To take it in:** 2 files, about 40 lines. **Kept pictures it moves:** 3: a plan with nothing in it, and a deck in no web.
- Commit 561a19b90. [More](siding.md)

## 12. The pool says which cards are not legal

**A drawing alone; nothing of it is built.** Critic A, who knows the app, put four cards that are not sold in the TCG into a deck in three rounds, three copies each, and was told nothing until the
deck said "1 issue". A legal deck took 92 presses, about 40 of them for this. The ✕ that stands on such a card in the deck would stand on it in the pool too, and a sentence would say why as it goes in, as
it does for a Forbidden card today.

![The pool today, and with the marks](pictures/ready-pool.png)

- **For someone who knows the app:** nothing moves. The card can still be added.
- **To build it:** small. The pool asks of each card what Legality asks of the deck's.
- **Needs from kai:** whether to build it. I would: it is the least work here for what it saves.

**Critic A's other finding, that a duel against the app lies hidden under *Table…*, *Ai and combos…*, *Search*, is answered by [the fifth](#5-new-duel-asks-who-you-play-and-the-app-is-one).**

## 13. The card's name where one asks what it can do

On a phone a tap on a card of the table opens what it can do, and nothing there said which card it is. The name stands at the head of that list now, for whoever may know it: a card face down across the table has none.
Lying down the card is read beside the table, and its name was under the picture and out of sight: it stands over the picture now.

| | Before | Now |
| --- | ---: | ---: |
| To learn what a card in the hand is called | 3: a tap, *Read it*, and closed again | 1 |

![A tap on a card in the hand](pictures/ready-name.png)

- **Tried by:** a stranger named the fault: 12 of the 27 presses below went on reading names. With the phone
  lying down another had to drag for the name after each new hand. Both halves were built after them. A fourth, lying down, read all five of its hand with a tap each; then it had scrolled
  the card's words, and the next card's name was out of sight. A card begins at its name now whatever the one before it was scrolled to.
- **For someone who knows the app:** the list is a line longer. At a desk nothing changes.
- **Needs from kai:** nothing.
- **To take it in:** 3 files, about 35 lines. **Kept pictures it moves:** 1: a card asked what it can do on a phone.
- Commit d127afc10.

## 14. A duel for two on a phone lying down

"For the two of us on one phone the table is far too small." On a phone lying down the height is all the cards have, and two rows of words stood right across it, over a column that was half empty. They stand in that column
now, over the card's words, and the table has their height. On a phone of 800 × 360 a card on the table is 33 wide where it was 22, and one in the hand 41 where it was 28: half as wide again, and a little over twice the picture. "End turn" is whole.

| Before | Now |
| --- | --- |
| ![The table a stranger found too small](pictures/ready-two-before.png) | ![The same table](pictures/ready-two-lying.png) |

- **Tried by:** a stranger and critic A named the fault, each by themselves. Another stranger then played three turns for two friends on it, with an attack and a move typed: 57 presses, 13 of them wrong
  ([what happened](#the-strangers-on-the-phone)). It stopped at one thing: the log's tab had no line of the log in it. **It has now**: its lines come before its head and Ai's buttons, which stand while Ai has a part in the duel.
- **For kai to choose from, for each gives something up:**
  - **(a) as it is built, and what I would take.** On a wide phone (914 across) the log stood beside the table and is a tab beside the card's words now, a press away. The box for a typed command is half as long. In
    that tab the way to Ai's "Your move" is gone while Ai has no part in the duel.
  - **(b) the page's own title row gone as well while a duel for two is played**: a card on the table about 40 wide, by the sum and not built. It gives up Ai's face, *More…* and the page's name, which would be a press away.
  - **(c) as it was, with the log beside the table on a wide phone**: there a card on the table is 28 wide where (a) has 39. A phone 800 across gains nothing from it, and stays too small to play on.
- **What it leaves alone:** a test hand, which has one row already; larger letters, which keep the rows across; a phone too narrow for the card's column.
- **To take it in:** 4 files, about 120 lines, on top of 10. **Kept pictures it moves:** none that 10 does not move already.
- Commit 46a151f1a. [More](phone.md)

## The strangers on the phone

26 December. A phone of 360 × 800 held upright, with the sixty made-up cards and no decks and no settings; all eleven redesigns in it. The goal: a friend's deck, copied from a message, a few opening hands,
the best of them played out, and then back to an earlier one. The phone is a window with a mouse for its finger.

| | Presses | Of them wrong |
| --- | ---: | ---: |
| The friend's deck in, through the setup | 3 | 0 |
| The first hand | 3 | 0 |
| Two hands more, reading two cards by the way | 8 | 0 |
| A monster and a Trap down, the next turn and its draw | 12 | 1, and 1 to come back |
| Back to an earlier hand | 1 | 0 |
| **All** | **27** | **2** |

It did not stop. The playing was four presses; reading what the cards are was most of the rest, at three presses a card. "Your deck went in with one tap on Paste, and Test hand, New hand and Previous hand are just
what I wanted. But you have to open every card to learn its name, and it keeps going on about tokens and some Ai I didn't ask for." It would open the app again tomorrow.

**What it stumbled on. None of it comes from the eleven:**

- **A tap at a card seen through the card's page opened Ai's setup.** It fell within the room a finger has round *Write its effect*. Nothing behind the page can be pressed, but the page has no ground of its own, so what is
  behind looks as if it could. This was the wrong turn. A plain ground under it would end that; it is Neue UI's rule for a drawer that there is none, so **kai is asked**. I would give it one. Nothing is built.
- **The Builder's first hint went along to Duel**, and said there "Press and hold opens it large", which is not so there. Mended in both apps (B1280), and no redesign.
- **No name in the list of what a card can do.** That is [13](#13-the-cards-name-where-one-asks-what-it-can-do).
- **The card's page speaks of writing effects and of tokens** to someone who has no Ai.
- *Draw…* and *Ch…* are cut, and *Draw…* reads as a button that draws. The numbers in the zones after a summon are not explained.
- Nothing on the Builder says "hand"; it guessed *Duel*.
- More than half of the page over the table is empty while the hand is at its foot.

**Lying down**, another stranger, the same goal, and then a duel for two on the one phone:

| | Presses | Of them wrong |
| --- | ---: | ---: |
| The friend's deck in | 4 | 0 |
| The first hand | 5 | 3 |
| Two hands more, and the names of the cards in two of them | 12 | 0 |
| A monster and a Trap down, the next turn and its draw | 6 | 0 |
| Back to an earlier hand | 1 | 0 |
| A duel for two on the table | 10 | 2 |
| One card down there, and the turn ended | 6 | 0 |
| **All** | **44** | **5** |

The three presses lost at first went into *More…*, looking for the word "hand". In New duel it took *A friend* for the friend beside it, and nothing said that the other deck was further down.
"For the two of us on one phone the table is far too small, and it doesn't tell us how to swap."

**Siding, upright**, a third stranger: 47 presses, 4 of them wrong. The place 10, nine out 9, nine in 9, one changed 2, a line of why 2, going second 9, the plan read again 6.
It also found that *Siding guide · PDF* could be made for ever with *Art* on: a fault of the Rust app as it stands, mended apart from these.

**A duel for two, lying down**, a fourth stranger, with 13 and 14 in it: two friends, one phone, from the Builder to the end of the third turn.

| | Presses | Of them wrong |
| --- | ---: | ---: |
| The table for two | 9 | 2 |
| The first turn: a hand read, a monster, a card face down | 11 | 1 |
| The phone to the other, and the card face down hidden from them | 4 | 0 |
| The second turn, a monster by typing "summon heron" | 6 | 0 |
| The phone back | 2 | 0 |
| The third turn: an attack, the life points, the end | 10 | 3 |
| Looking back at who did what | 15 | 7, and given up |
| **All** | **57** | **13** |

The log is mended since, and nobody has met it so. **What else it stumbled on is in the app as it stands, and is left:** nothing says to hand the phone over, and the other's hand opens at once; a card face down shows through
to both until *Only this seat's eyes* is on; *Attack* is offered in the Battle Phase alone, and nothing says so before; *A friend* is a friend on another device, and *Both sides* reads as playing alone; no ATK is in sight
before the damage. "The phone never says when to hand it over." They would play the next one with paper cards while they sit side by side.
