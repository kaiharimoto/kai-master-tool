# Neue UI · Material: design rounds

Material is Neue UI's third version, between Light and Dark: a ground that is a pixel matrix, digital and in colour,
subtle, layered and alive (kai, 2026-12-07). These are proposals for kai to react to; nothing here is app code.

## Round one (2026-12-07, revised the same day to NEUE-UI.md at `claude/neue-ui` afe4376)

`round-1.html` is one self-contained file (fonts and card pictures inlined, no network). Open it from disk. It shows six
grounds under two screens set in NEUE-UI.md's type and grid (labels 12/16 Medium, text 14/20, titles 20/28, modules of
104): the builder at 1920 × 1080 (board 01) and the phone's Decks list at 412 × 916 (board 10). Controls: proposal (keys
1–6), intensity, cell size, speed, hue or palette, where colour comes from (Phosphor and Cast light), the ground's
lightness, quiet words at 62/70/78 %, quieting under words, a menu or a dialog over the page (the slots `hold` and
`recede`), screen on or off, desk or phone, a still frame, freezing the clock. Every number is measured live.

| | Cell | What moves | Where colour lives | Sits |
|---|---|---|---|---|
| 1 Strata | square pixel | three noise fields at three scales and speeds, parallax | everywhere, faint; hue turns every 8 min | dusk, L 0.35, white ink |
| 2 Phosphor | LED dot with glow | an excitable medium: slow rings of light | lit dots only: its own hue, or the nearest group's marker | deep, L 0.30, white ink |
| 3 Triad | RGB sub-pixel stripes | a domain-warped flow | only in the stripes' balance (grey from afar) | mist, L 0.84, black ink |
| 4 Tide | raster dash | two noise scales and a wide band passing every 36 s | a duotone, four palettes | dusk, L 0.35, white ink |
| 5 Type case | a mark (point, dash, cross) | a slow field, each cell easing between marks | one low hue drifting over 10 min | mist, L 0.84, black ink |
| 6 Cast light | square pixel, two depths | coarse far and fine near layers, parallax; light breathing | only light thrown by the deck: the group markers' colours | dusk, L 0.37, white ink |

**What the measuring found.** With white or black ink at 7 : 1 and quiet at 62 % reaching 4.5 : 1 (NEUE-UI.md §9.2's
slots), a ground can sit at OKLab lightness 0.40 or below, or at 0.78 or above. Quiet at 70 % widens that to 0.44 and 0.70,
where ink's 7 : 1 becomes the limit; nothing in 0.44–0.70 reads. So "in-between" means a dusk or a mist, not a mid-grey.

**Against NEUE-UI.md §9.2:** "take a colour from a card" is ruled out there. Cast light and Phosphor take the group
markers' colours by default (the user's own, content under §11); the cards' art colour is kept as an option for kai to
judge (`6-castlight-desk-cardart.jpg`). Nothing is drawn inside a card, and no box or scrim stands behind type: a menu
stands on the ground's own still state (`hold`, feathered, no edge), and a dialog on its `recede`, painted over the page
at 88 % like the flat looks' veil.

`round-1/`: each proposal on the desk (`-desk.jpg`), under a menu (`-desk-menu.jpg`) and a dialog (`-desk-dialog.jpg`),
and on the phone (`-phone.png`), at 2x, 40 s in at intensity 0.5; `0-page.png` is the page. Desk stills are JPEG at
quality 92 because a 3840 × 2160 PNG of card art is about 8 MB.

Rebuild: `python3 tools/neue-ui-material/build.py --cache <dir>` (downloads the card pictures once), then
`node tools/neue-ui-material/shoot.js` for the stills and each proposal's numbers.
