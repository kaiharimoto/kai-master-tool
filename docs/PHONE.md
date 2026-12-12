# Working on the phone

## Deck building

The default **Overview** fits Main, Extra and Side together. **Deck** gives the deck more room. **Split** keeps
the pool below it. **Pool** fills the screen with search results. The dock can also be dragged between stops.

For precise placement, spread two fingers over the deck or choose **View › Compact cards**, **Standard cards**
or **Large cards**. Use **View › Overview** or pinch back down to see the full deck. The phone remembers the
choice locally. Turning groups on keeps the colour outlines in Overview. Open **Groups** for names and details.

## Duel Companion

Open **More › Duel Companion**. On Android, open **More › Add shortcut** inside Companion and confirm with the launcher. If the launcher supports pinned shortcuts, drag it into a folder like any other shortcut. A shortcut opens the same activity and keeps the current match.

- Tap the round clock to start or pause it. **Time** sets the duration. A fresh timer starts at 50 minutes and continues below zero. The elapsed-time deadline keeps running when the screen sleeps.
- Tap a player's total to subtract, add, set or halve life points. Quick changes, the history and undo keep the arithmetic visible. Next game resets both totals and retains round time. Notes and the current match stay on this device.
- **Cards** follows the builder until you choose a saved list under **Deck**. One entry represents each card across Main, Extra and Side. Search the entire installed catalog by English name or passcode. Tap an entry for its English face. Tap again to return. Use **English text** for a larger transcription. A missing image falls back to text. The single-card view hides the gallery when handing over the device.
- Toggle foil on the face. A supported Android phone uses relative rotation while the face is visible. Phones without that sensor use the existing tilt fallback.
- **More** chooses Light, Dark, Material or the app appearance. **Standby** removes animation, hides the controls and lets Android put the screen to sleep. Tap to return.
- Check with the event judge about phone, timer, notes and reference use before play.

## Phone preview on a desktop

Open **Settings › Diagnostics & performance › Phone preview › Open phone**. This is the shared Compose UI with phone form factor and touch-first controls. Rotate in Settings. A smaller desktop scales the window to keep the logical phone dimensions. Both windows edit the same builder, database, guide files and preferences. Each window has its own navigation, pointer and drag geometry. Only the main app starts sync and autosave.

For a connected operator, call the existing tools with these inputs.

| Tool | Input |
| --- | --- |
| `desk_action` | `{"action":"PHONE_OPEN","width_dp":390,"height_dp":780}` |
| `desk_action` | `{"window":"phone","action":"GO_DECKS"}` |
| `desk_action` | `{"window":"phone","action":"OPEN_GUIDE"}` for the current builder deck |
| `desk_tree` | `{"window":"phone"}` |
| `desk_screenshot` | `{"window":"phone"}` |
| `desk_action` | `{"window":"phone","action":"DISMISS"}` |
| `desk_action` | `{"window":"phone","action":"DUEL_COMPANION"}` |
| `desk_action` | `{"action":"PHONE_ROTATE"}` |
| `desk_action` | `{"action":"PHONE_CLOSE"}` |

Wait for the window to draw before inspecting it. Omitting the window target selects the desktop. Screen captures use window pixels. A closed phone target fails explicitly. The preview uses the desktop runtime for fonts, hardware, storage, browser and system services. Test Android-only behavior on an emulator or phone, including launcher confirmation, soft keyboard, sensor rotation, hardware graphics and lifecycle. The Android smoke workflow exercises Companion launch, standby, card access, the phone grid and Material stability.
