The next release (Neue 1.2.25, APK v1.5.0, unless the lead numbers it otherwise): Material offered to everyone, memory given back while the app rests, and a fix for the phone's keyboard taking a field's typing away.

## The look

- **Material is offered.** Settings › Appearance › Look offers Light, Dark and **Material**, a coloured ground of slowly moving pixels between the two. It was built for 1.2.24 and held back until now. Its one switch, Motion, still stands under it, and it rests with the rest of the app.
- **Ai can choose it too** when you ask (`look`). It writes the theme Dark beside it, as Settings does, so an older build reads its nearest flat look.

## Memory

- **Memory given back at rest** (the desktop). About two minutes into a rest (a minute with no input, or the window in the background), the app hands memory it is not using back to the system, and takes it again at your next key or click. On by default; **Settings › Diagnostics › Memory at rest** turns it off on this device. Each change is written in the app's log ("rest give-back: …"). A soak measured about 130 MB less at rest; it is measured on kai's PC after it ships.

## Phones and tablets

- **The keyboard no longer takes your typing away.** When the soft keyboard went down, the app let go of whatever field had the typing: one you had just tapped into while a keyboard that failed to stand up was going down, or one tapped as the system's own PIN keyboard went away. Now it lets go only of the typing its own keyboard served, once that keyboard had fully stood up (`KeyboardLetGo`). On Android the app's log says each keyboard change beside the focus it moves (`NeueFocus`).

## Stored data

- **One new preference, `restGiveBack`** (on by default, this device's own, never synced; Ai does not change it). An older build ignores it. `OldDataTest` holds a document from before it.
- No preference renamed, no schema change, no deck-file change.
