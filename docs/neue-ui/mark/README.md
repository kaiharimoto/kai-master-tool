# The outside mark

Ai's still mark, alone, for places outside the app (NEUE-UI §17): the published page's favicon and icons, and the
connector's icon on Claude. Drawn from the app's own traced geometry (`AvatarGeometry`, through the boards' `avatar.py`)
as `AiAvatar` draws it at rest. No text, no box, no border, no gradient. `python3 make_mark.py` writes every file here
again, and checks each one.

| File | What it is |
|---|---|
| `mark.svg` | The master: the head as the app draws it under 40 px (body, white ring, eyes). It reads at 16 px. |
| `mark-full.svg` | The whole face, veins and cheeks, as the app draws it from 40 px. |
| `mark-light.svg`, `mark-dark.svg` | The master on a square of paper or of ink, for a place that needs a tile. |
| `mark-48.png` … `mark-512.png` | The whole face, transparent (48, 96, 192, 512). |
| `favicon.ico` | 16 and 32 (the head alone) and 48 (the whole face), each drawn at its own size. |
| `apple-touch-icon.png` | 180 × 180, the whole face on an opaque square of paper. |

The white ring round the head is what lets the mark read on a dark ground (a dark tab bar, the ink tile). The app draws it
thicker as the face gets smaller, so each PNG is drawn from an SVG made for its own size.

`python3 make_mark.py --app` also writes the app's own icons, all Ai's mark (NEUE-UI §16; kai, 2026-12-08: "the app icon
itself though should be Ai"): the installers' `app/neue/icons/neue-ai.{ico,icns,png}`, the window's
`app/neue/src/jvmMain/resources/icons/neue-ai.png`, and the APK's adaptive launcher layers in
`app/androidApp/src/main/res/drawable-nodpi/`: `ic_launcher_ai.png` (the whole face, 56 dp of the 108 dp layer, inside the
66 dp safe zone, on the adaptive icon's paper ground) and `ic_launcher_ai_mono.png` (its silhouette, ring with it and the
eyes cut out, for Android 13's themed icons). Each is checked as it is written.
