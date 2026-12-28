# The notes of 1.3.8 and 1.5.14, read against the code (26 December)

Read: `docs/releases/drafts/neue-v1.3.8.md` and `v1.5.14.md` (cd2f6c0ba), each line against the lead's tip b5914ee10, and Kotlin's commits since 129f1fce3. What is
joined and not on that tip yet was read on the branch it came from, by its row in `BUGS.md` and its diff. Nothing was run for this.

## Told, and not so

1. **Good to know, both files: the way to Ai's notes.** `Ctrl K` and "memory" finds nothing. The palette's line is "Ai's brain: read and edit what it knows"
   (`NeuePalette.kt:316`), and it is found by "brain". *Read Ai's memory* stands under *More…* in Ai's panel (`AiDirectory.kt:129`). Better:
   > To look: press `Ctrl K` (`⌘ K` on a Mac), type "brain", choose *Ai's brain*, and look under *Deck notes*, *Deck guides* and *Webs* …

   In 1.5.14: "To look: open the search, type "brain", choose *Ai's brain* …". Whoever has given Ai another name sees that name there.
2. **A guest sees their own Deck: "Both sides need this version."** True of a game between two devices. A friend in the Lounge has the page from the host, so there the host's is enough.
   Better: "In a game between two devices both need this version."

## Told, and could mislead

3. **A deck you didn't save is copied**: the note with *Open* goes after a minute and does not come back, the copy stays. Add: "The copy also stays in the `recovered` folder
   (Settings › Diagnostics & performance › Data folder › *Open*)." Not in 1.5.14, whose folder no Files app shows.
4. **A deck deleted elsewhere stays open**: its guide and its playbook do not, as the note in the app says. Add "but its guide and playbook are gone".
5. ***Update* shows the notes as plain words**: these very notes are shown by the old version. "From the next update on, …".
6. **The last things are waited for as Neue closes**: for some seconds, not for ever. "Neue waits a few seconds for …".
7. The comment at the foot can go: B1156 and B1217 are joined.

## Not told, and somebody would notice (all joined, both apps, by the lead's list)

| For | A line, if wanted | Row |
|---|---|---|
| Both, Ai | An answer that takes longer than ten minutes is no longer cut off while its words still come: a slow model on your own computer can finish. | B1174 |
| Both, Ai | When a provider is busy, Neue waits as long as it asks, up to a minute, and says so; what went wrong is said in words, and an empty answer is said to be one. | B1171, B1172, B1175 |
| Both, Ai | A conversation too long for its model says how to go on: *Start fresh with a summary*. | B1178 |
| Both, duel | You can put a Field Spell over your own: the old one goes to the GY. | B1192 |
| Both, duel | The arrow of an attack goes once its damage is applied, and what a drag will do can be read whole. | B1077, B1076 |
| Both, duel | *Say the moves aloud* reads the other player's moves too, as the setting says. | B617 |
| Both, duel | Combos you kept play again as you made them: a Summon in Defense, a face-down banish and a Flip Summon stopped or changed them. | B1078, B1079 |
| Both, builder | A card Neue doesn't know can be moved, read and taken out of a deck. It showed its number and couldn't be pressed. | B923 |
| Both, builder | A card dropped on a new deck in the moment *Auto save* first saves it lands. | B580 |
| Both, sync | A WebDAV address that answers with a sign-in page is no longer taken for an empty folder; a busy server is said to be tried again. | B1165, B1167 |
| Both, sync | With a phone paired, sync comes to rest: it sent the same few files at every sync. | B1190 |
| Both, sync | A file lost from the sync folder, or cut off half-way, is sent again by the device that has it. | B1161, B1162 |
| Desktop | Where the system can't open a folder, Neue says where it is, to copy. | B1191 |
| Desktop | In the Lounge a friend on a bad line keeps their place, and a press made twice counts once. | B1219 to B1223 |
| Phone | After *Undo* a note says that Search or Ai waits for you. | B1202 |
| Phone | Two fingers tapped on a dialog no longer undo the deck behind it. | B1112 |
| Phone | *Ai's brain*, *Replays*, *Join a table* and the Mapper's *Map again* can be reached, lying down and with large letters. | B1109, B1110, B1214 |
| Phone | Deep zen shows the whole deck. | B1187 |

The five I would take, where there is no room for more: B1174, B1192, B923, B1190, and on the phone B1112.

## Told, and right as it stands

I found nothing wrong in the other lines; most were read in their own commit, the smaller ones by the words the app says. Three were looked at twice: *The last siding plan* (an empty `siding` stands beside the old tool's, so a build before it reads none either); *shows the one made
later* (the last with anything in it); and *keep their format*: no field of the settings, Prep or the database moved. Two files are new, both this device's alone:
`ai/run/unsent.json` and `backups/last-restored.txt`.

The equal ATK of two monsters (763faf948), the backups in Settings (B1188) and a library that does not open (B1087) are among the commits, and are in 1.3.7 already or changed nothing a person sees:
rightly not told.
