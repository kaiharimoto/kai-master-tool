# The Lounge, and two devices at a table

Paths are under `rust/crates/`. How a person opens it: `docs/LOUNGE.md`. How its page is made: `docs/rust/LOUNGE-PAGE.md`.

**What it does.** A person opens a door on their computer; Cloudflare's tunnel gives it an address; friends come in with a passcode and duel in
their browser, at the app's own table. Two devices on one network can also duel straight, by a code.

## The files that matter

| File | What |
| --- | --- |
| `neue-core/src/duel/lounge/` | Who is here, the rooms, each room's duel, the passcode and its limits |
| `neue-core/src/duel/net/` | Two devices: the host decides, the guest is sent what its seat may see |
| `neue-net/src/lounge_door.rs`, `ws.rs`, `tunnel.rs`, `table.rs` | The sockets |
| `neue-pages/src/lounge/host.rs`, `center.rs` | The Lounge on the person's computer, and its door opened and shut |
| `neue-pages/src/lounge/client.rs`, `lobby.rs`, `guest.rs` | A member's side, the same in a browser and in the app |
| `neue-pages/src/lounge/desk.rs` | The person's own way in from the duel page, and the lobby as they see it |
| `neue-pages/src/lounge/host/ai.rs` | Ai at a room's seat or in its talk: a session each, with nothing of another's |
| `neue-core/src/duel/lounge/room_kept.rs`, `neue-pages/src/lounge/host/kept.rs` | A room's duel on the disk after every move, sealed, so that an app that crashed goes on with it |
| `neue-pages/src/lounge/host/guests.rs` | Who has been here, for the host: when, with how many decks, and one let go of |
| `neue-pages/src/lounge/sides.rs` | The strip a deck is sided on between two games, here and at a table of two devices |
| `neue-app/src/lounge/pictures.rs` | The cards' pictures asked of their maker, one at a time and never sooner than it says |
| `neue-pages/src/pages/duel/net.rs` | Two devices, as the app holds them: the host's side and the guest's |
| `neue-guest/` | The page's window in a browser, and its little script |

The page is the app: `neue-pages` built for WebAssembly. What a friend never comes to is left out by `crate::GUESTS_ALONE`, which is true there
alone.

## Add something friends can do

1. A message in `neue-core/src/duel/lounge/lounge_wire.rs`. The door and the page come from one version, but a page may stay open over an
   update: an unknown message is passed over, never an error.
2. Who may, and what comes of it: `lounge_rules.rs`, with a test. **The host decides**; the page only asks.
3. The host's answer in `lounge/host.rs`, the member's side in `client.rs`, its drawing in `lobby.rs`.
4. A limit to its length and its pace. Everything from a browser comes from a stranger.
5. `tools/lounge/page.sh`, then `tools/lounge/walk-rust.sh`: two friends and a watcher in Chromium. The first needs Emscripten; `rust.yml`'s
   `lounge` job has it.

## What breaks when done wrong

- **Something hidden sent, and hidden by the page.** A friend can read what the browser was sent. Only a `DuelView` leaves this computer:
  `neue-lanes --test hidden_net`.
- **A thread, a file or a network call in what the page runs**: a browser has none of them.
- **The page grown past 5 MB** as sent: `page.sh` refuses it.
- **An address believed from a header** that did not come through the tunnel.
- **The person's own things in the page**: the name of a file, a deck nobody brought, what Ai knows.
- **A room's file readable by the one at the computer.** It has both hands and the shuffle's numbers in it. It is sealed with a key among the app's
  others, and without a key none is kept.
- **A guest who goes by the host's name**, or by a name that reads as it (`hosts_name.rs`). Every name from a browser is one plain line, and quoted to
  Ai.
- **A browser that forgot its friend.** They are known by a cookie of the door's too; what is kept of them is let go of by the host's press.

Its tests: in `neue-pages/tests/` `lounge_*`, `duel_net`, `duel_link`; in `neue-net/tests/` `lounge_door`, `table`, `tunnel`; the lanes that
start `lounge-`; `neue-core --test room_kept --test hosts_name --test net_match`; `neue-lanes --test guest_law`, for what is in the page at all. A whole
evening of eight friends in real browsers, hours of it in minutes, is `tools/lounge/evening.py`; its head says what it needs.
