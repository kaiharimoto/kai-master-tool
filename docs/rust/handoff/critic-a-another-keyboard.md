# Somebody whose keyboard is not American (critic A, 1 January)

The real window at `7a84e7914a` on Linux, with the system set to German, French and Brazilian and the keys pressed by what is printed on them; the rest from the table of 311 rows, held against each keyboard. What Java hands the app of today was asked of Java itself on the same screen. Not walked: Windows and a Mac (by reading the window's library: it takes AltGr's Ctrl and Alt away, so AltGr is no shortcut there), a Japanese keyboard, a tablet with a keyboard (Android names its keys by the layout, as today's app does).

## What is wrong

**The app takes a key by its place on an American keyboard, not by what is printed on it** (`neue-app/src/keys.rs`, `neue-guest/src/keys.rs`). The note there says that Compose does so too. It does not: on a German keyboard Java says Z for the key Z and Y for the key Y, on a French one A for A, Z for Z and M for M. So this is **new with the switch**, for everybody in Germany, Austria, Switzerland, France and Belgium.

| Keyboard | One presses | What happens | Seen |
|---|---|---|---|
| German | Ctrl Z after a card was taken out | nothing: it stays out | in the window |
| German | Ctrl Y | **it undoes** | in the window |
| German | Y in a duel, *Yes* or *No response* | that is Z's place, and nothing; the key Z says yes | by the table |
| German | Ctrl - , smaller | nothing; ß does it | by the table |
| French | Ctrl A in a field | nothing is chosen, and the next key takes one letter | in the window |
| French | Ctrl Z | nothing; Ctrl W undoes | by the table |
| French | A at the table, *Activate* | **it resolves the chain**, and Q activates | by the table |
| French | W in Present, white screen | nothing; Z does it. In the World Ctrl Z closes a window | by the table |
| French | M, held, to speak | nothing: the key has no name at all. The key , does it | in the window |
| all three | / for the search or a move | nothing; - does it on the German one, ! on the French, ; on the Brazilian | in the window |

Every label in the help, the palette and the bar names the key that is printed, so all of them are wrong there.

## What is right, and must stay

- The digits work on a French keyboard without Shift, in the window: Ctrl 1 to 9 and the table's zones. Java on Linux did not manage that.
- In a field everything is written as printed: @ € { [ \ ß é à ç ñ, and no shortcut fires.
- Nothing cannot be done at all: every one of these has a press, and a move can be typed after Ctrl L or any free letter.

## The cure (must)

1. **A letter by what is printed**: where the key writes a to z without a modifier, that is its name (`key_without_modifiers` of winit; `event.key` in the browser). Where it writes another alphabet (Russian, Greek, Japanese kana), its place, as now.
2. **A digit by its place**, as now, unless the key writes a letter.
3. **A sign by what is written**, Shift or not: / = + - , . [ ] ` are the table's keys whichever key makes them, and that Shift is not counted. Where a key writes none of them, its place, as now. So ß still makes it smaller, and + larger.
4. **A key let go of has the name it had when it was pressed**, or a held M never ends where Shift or the layout changed meanwhile.
5. With AltGr down a letter is written and is no shortcut outside a field either, as on a tablet (`writes`).

Tests: one table a keyboard (de, fr, br, ru), key by key, name by name. They need no window. The friend's page in a browser has the same file and needs the same.

## Should

- [ and ] are made with AltGr on a German, French or Brazilian keyboard, so *Bring forward* and *Send backward* in Present cannot be pressed as they are written. The menu has both. A second pair, such as Ctrl Page Up and Ctrl Page Down, would be enough, and may wait.

## Does a wrong key close, delete or send something?

Every row of the table was asked what it gets on a German and a French keyboard. Only these get another row's act, all of them taken back by *Undo*:

- German: Ctrl Z redoes and Ctrl Y undoes, in the Builder, in Present and at the table.
- French, at the table: A resolves the newest link and Shift A the whole chain; Q activates and Shift Q attacks. At a table with somebody else a resolved chain is seen by them before it is taken back.
- French, in the World: Ctrl Z, pressed to undo, closes the window in front. Its content stays.

Nothing in the table quits the app, and no deletion or sending lies on a key that moves.
