# Neue UI · Material: design rounds

Material is Neue UI's third version, between Light and Dark: a ground that is a pixel matrix, digital and in colour,
subtle, layered and alive (kai, 2026-12-07). These are proposals for kai to react to; nothing here is app code.

## Round one (2026-12-07)

`round-1.html` is one self-contained file (fonts and card pictures inlined, no network). Open it from disk. It shows six
grounds under the builder set in Neue UI's manner, on the desk and on an upright phone, with controls for intensity, cell
size, speed, hue or palette, the ground's lightness, quieting under text, the screen on or off, a still frame, and
freezing the clock. Every proposal's numbers are measured live on the page. Keys 1–6 switch proposals.

| | Cell | What moves | Where colour lives | Sits |
|---|---|---|---|---|
| 1 Strata | square pixel | three noise fields at three scales and speeds, parallax | everywhere, faint; hue turns every 8 min | dusk, light ink |
| 2 Phosphor | LED dot with glow | an excitable medium: slow rings of light | lit dots only, taken from the nearest cards | deep middle, light ink |
| 3 Triad | RGB sub-pixel stripes | a domain-warped flow | only in the stripes' balance (grey from afar) | fog, dark ink |
| 4 Tide | raster dash | two noise scales and a wide band passing every 36 s | a duotone, four palettes | dusk, light ink |
| 5 Type case | a mark (point, dash, cross) | a slow field, each cell easing between marks | one low hue drifting over 10 min | fog, dark ink |
| 6 Cast light | square pixel, two depths | coarse far and fine near layers, parallax; light breathing | only light thrown by the cards | deep middle, light ink |

`round-1/` holds the stills at 2x: each proposal at the desk (1440 × 900) and the phone (390 × 844), 40 s into its
animation at intensity 0.5, and `0-page.png`, the page itself.

Rebuild: `python3 tools/neue-ui-material/build.py --cache <dir>` (downloads the lab deck's card pictures once), then
`node tools/neue-ui-material/shoot.js` for the stills.
