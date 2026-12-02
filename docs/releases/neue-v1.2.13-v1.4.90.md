# Release notes — neue-v1.2.13 (desktop) and v1.4.90 (APK)

*After neue-v1.2.12 / v1.4.89, on kai's word.* From `claude/deck-brain-finish`, which fast-forwards `main` from faaec589.
The rest of Phases O and W that was designed and not yet built, a slice at a time. **Nothing here changes play at the table
unless you turn it on.**

## New
- **Your own agents' models** (Settings › Ai › Agents' models › Your own): each kind of agent — scouts and advisors — on a
  connection of your choosing, with its connection's own model, the newest of a family, or a model you name by id, and how
  hard it thinks. Choosing Your own starts from the preset you had, so nothing changes until you edit a role. The start
  dialog still says what each resolves to and its price before a run.
- **Sleep's own profile** (Settings › Ai › Sleep): the minutes Sleep with Ai may take, a spending cap at list prices (a cap
  needs a model the price list knows, else the sleep refuses rather than run unpriced), its connection, how hard it thinks,
  and whether it proposes merges, distils or both. The brain's dialog says the profile beside the Sleep buttons. Every change
  a sleep proposes still waits for your Keep. The default is exactly the sleep as before: ten minutes, no cap, the panel's
  connection, medium thinking, merges and distils.
- **Courses of a deleted deck** (Fine Tuning › Study a course): a course outlives its deck, as before; now it is listed as
  belonging to a deleted deck, and **Point at “this deck”** moves it to the deck open in the builder — its notes, pages,
  replays and exams with it. What it wrote into the deleted deck's guide went with that deck: study it again to write it into
  this one. Refused while a study or an exam runs, for a deck not saved, or where the deck already has that course.
- **Your phone tells you what your desk's run is doing** (APK, paired with the desk's Remote): close the Your desk screen while
  a run is going and the phone keeps following it — a quiet "Following your desk" notification while it does — and says each
  new question the desk asks and when a run finishes, once each, on a channel of its own ("Your desk") you can mute alone.
  Once nothing is going, it lets go. Open, the screen shows it all and nothing is notified.
- **More patterns for the brain's insights** (with Insights on, Settings › Ai): besides losses by card and disagreements, the
  miners now find where your **misplays** cluster (by phase and opponent, from your reviewed duels), **dead ends** (cards whose
  hands reach no board more often, from the goldfish runs you kept) and **Shootout's called lifts**. Each is a pattern to look
  into: only a card's losses can be tested as a hypothesis, and adding anything to the playbook stays your click.
- **Shootout's opening patterns, also by Ai's code** (Shootout › results › Opening patterns): when the deck has a classifier
  Ai wrote and this computer admitted, "Also by Ai's code" sorts every hand by it and reads its classes off the same fit as
  the rest, called by the same Holm correction. A reading of its own: a card's rating and the win rates never move.
- **Do agents together answer better than one** (Test scores, its last section): the code-graded questions — hand odds,
  rulings, card truth — asked twice on your connection, once by a lead that may send up to three scouts out at once and once
  by one loop, each question held to the same 120k tokens (past it, not passed). Read as pairs: the items they split, a
  McNemar test, and what a passed item cost each. Your Run alone; API connections only; kept nowhere.
- **Pairs with and without the brain, played by themselves** (Duel › Ai vs Ai › More options, once a seat plays without its
  brain): choose 5, 10 or 20 pairs and one Start plays each deal both ways, one match after another, the order alternating
  pair by pair; Test scores reads them paired. Off by default — one match, as before. Stop ends the series. Only deals played both ways are counted, and a series stopped short says so
  beside its number ("stopped at 7 of 20 pairs: read with care"): a stop chosen while watching can flatter either arm.
- **Sleep's marks and archive travel between your devices**: what a sleep pinned or cooled, and what it archived, now syncs —
  each merged since the last sync, keeping what either device added: a pin, a cold mark or an archived entry added on one
  device stays, and one taken away on one device (an unpin, an uncooled entry, an undo) goes where the other device left it
  as it was. A sleep's own records and the brain's check records stay on the device that made them.
- **Review from the phone**: a crew's changes waiting for your Keep are listed on the phone's Your desk screen — what made each,
  on what, and what it changed — and kept or undone one at a time. The phone's unlock shows the change before it is signed;
  nothing is kept by itself, and an undo never writes over what changed since. What you sign is the change as your
  phone showed it: if the desk's change is no longer that one, it is refused and the phone asks you to open the review again.
- The phone's "Your desk" notifications show only "Your desk asks" or "A run finished" on the lock screen; their text once
  unlocked. Each question and run has a notification of its own.
- **The remote through sync** (APK, paired with the desk): when your phone cannot reach the desk, the Your desk screen shows the
  desk as it last synced, and what you do there goes as a letter through your sync — signed after you unlock, numbered, taken
  at the desk's next sync and applied as if pressed there. A letter seen again, more than three days old or not signed by your
  phone is refused; the desk writes back what it did. Minutes, not seconds, and no open port. What the desk writes there is
  sealed with the desk's own key, the one your phone paired with: a feed or a reply your desk did not seal is never shown or
  believed. Every yes, here and on the home network, signs the question as your phone showed it, so a yes is never applied
  to another question.

- **The remote through your door** (Settings › Ai › Remote › Also through your door; off by default): a paired phone away
  from home reaches the desk through the Lounge's door and its tunnel, at the door's own `/remote` path. The same mutual TLS
  pinned both ways runs inside, end to end to the desk, so the door and the tunnel carry only ciphertext; every yes is still
  signed after the phone's unlock over a nonce the desk issued. Pairing stays on the home network: through the door a phone
  the desk has not pinned gets nothing. Never the Lounge's passcode, never a page's socket, at most four at once and thirty a
  minute. The Lounge's door must be open and its address set; the phone tries home first, then the door.
- **The remote, held to a security red team** (on 680dbe9c; no way past the pins, no replay, no forgery found; six things
  tightened):
  - **What you sign is what you were shown, whole.** Questions, changes and schedules reach the phone unclipped (long words
    shown in full), and the phone works out what it signs from what it shows. Confirming a schedule shows its whole card —
    what it does, how often, under which profile and within what — on the screen and in the unlock prompt.
  - **Schedules' fingerprints are SHA-256 now.** Every schedule you confirmed before asks for your yes once more. A schedule
    can no longer run more often than hourly, whatever a synced file says.
  - **Turning Ai off turns the remote off**: the door closes and nothing a phone sends is acted on, by the door or by sync.
    Settings › Ai keeps the Remote row while Ai is off, to close the door and unpair a phone.
  - **The door can't be held shut**: the door end and the home network have places of their own; a connection gets ten
    seconds to finish its handshake on a paired phone's certificate, and when every place is taken the oldest unfinished one
    gives way; at most two at once from one address through the door.
  - **The lock screen says only "Your desk asks" or "A run finished"**: what it is about is read in Neue, unlocked.
  - **A crew started from the phone names its deck**: the deck open on the desk is shown and signed, and the desk refuses it
    if another deck is open by the time it arrives.
  - **Letters are read a few at a time**: each file's size checked before it is read, the next thirty by number.
  - **Checked again** (a second, independent look at those fixes):
    - Confirming a schedule shows every field you are saying yes to: what it may write, delete and reach, what it may touch,
      card effects, how many agents at once and how deep — the card and its fingerprint are read off one list.
    - A flood of connections on your network can no longer hold the door or exhaust the computer: one watcher for every
      handshake's deadline, a couple of unfinished ones per address, and the door keeps listening whatever it is sent.
    - Through your door, more connections reach the desk than it has places, so a stalled one gives way to your phone.
    - An item too long to show whole on the phone is named there with "open it on the desk", never signed from the phone;
      the feed as a whole has a size limit, and so has the phone's line.
    - Synced files are checked for size before they are read, off the screen's thread; only letters named as a phone
      names them, from the phone whose folder they are in, are read.
    - Ai turned off on another device closes the door too, and letters sent while Ai is off are answered "Ai is off",
      never kept to apply later.
    - Fingerprints of questions and changes are the whole SHA-256; a confirm refused because the phone and desk are on
      different versions says so.

- **Reviewed before release** (the brain's half):
  - Opening patterns by Ai's code sort the hands off the window's thread, so the window never freezes while they run.
  - Their classes are a reading of their own: choosing a classifier never changes which other patterns are called, and
    never reaches the guide or the brain's insights. A press on a class's number lists its hands.
  - Sleep's connection is used for everything a sleep does: running, resuming a batch, its estimate and its buttons.
  - Its dollar cap now covers a Deep sleep's answer probes, and a failed ask's cost is counted too.
  - Sleep's connection and each kind of agent's connection are this device's own now, as connections are. One chosen on
    another device and not set up here is read as the panel's, said so, never a refusal.
  - A guide forward undone on one device stays undone after a sync.
  - A pairs series that ends in a draw says so, and only a series you stopped is called stopped.

## Stored data
- `AiPrefs.routes` (synced) already held your own routes; the editor writes them.
- **New field with a default**: `AiPrefs.sleep` (Sleep's profile) — **synced**, the person's alone (a safeguard Ai never
  sets). An older build reads the document without it and writes it back as it found it.
- A course pointed at a deck rewrites its own `ai/courses/<id>/course.json` with the new deck's id and name; every other field
  is kept (held by `OldDataTest`).

- **New fields with defaults**: the remote's feed names the door (`RemoteFeed.door`, "" for none) and the phone keeps it
  with its paired desk (`door`); the desk keeps whether phones may come through (`remote/through-door`, this device only).
  Older shapes read as no door (held by `OldDataTest`, `PhoneRemoteTest`).

- **New field with a default**: an Ai vs Ai record names the series it was a game of (`series`, absent on every other
  game and every older record).

- **Changed fingerprints**: a schedule's yes on the desk is kept by a SHA-256 fingerprint now; the yeses kept before no longer
  match, so each schedule asks once more before it runs. New fields with defaults: the remote's feed sends each schedule whole
  and the open deck (`schedule`, `deck`, `deckName`), and a Start names its deck — older shapes read as none.

- **New fields with defaults**: `AiPrefs.sleepConnection` and `AiPrefs.routeConnections`, this device's only (never synced):
  Sleep's and each agent role's connection. A connection an older build kept in the synced profile or route is read until
  this device chooses its own (held by `OldDataTest`).

## Devices on different versions
- The remote's letters live in Ai's synced folder (`ai/mail/`): a phone's own folder and the desk's; the last number seen from
  each phone stays on the desk (`ai/remote/mail-seen.json`), never synced.
- **Update every device.** A device still on neue-v1.2.12 / v1.4.89 keeps Sleep's marks and archive to itself: it never sends
  them and never takes them, so what it marks is not merged until it is updated.
