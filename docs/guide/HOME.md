# Custom guide homes

Open a deck’s reader and choose **Contents → Guide design → Custom**. Set the artwork and the two sizes independently. Preview the draft and save it to this guide. **Standard** turns the design off and keeps the draft. **Copy design** and **Import design** transfer layout, component, styling and settings. The destination keeps its own chapters, counts and key tagline.

## What the reader shows

The home lists every chapter. Scrolling enters the first chapter, and the contents rail fades in on wide screens. In the interactive HTML guide, layout B reserves 20% of the viewport for Contents and 2% for each gutter. The text and the illustration margin sit together in the centre of the remaining space. Body text uses Instrument Sans at 17 px with 1.55 line spacing and a maximum measure of 36 em (612 px). A 54 px rhythm sets the spacing for headings, paragraphs and sections.

An author photo or the first callout beside a passage can use the right margin. A standalone ruling keeps its text in the reading column. At 840 px and below, artwork and notes appear inline in reading order. The Contents button still opens the searchable index. The same screen rules apply to preview, exported HTML and published sites.

To add chapter progress and a bookmark to an interactive guide, put `#deck-size { --guide-reader: progress; }` in the guide's home CSS. The bar under the running title shows progress through the current chapter. Marks show where later sections begin. On returning to the cover, **Continue** sits beside the saved chapter on phones and beside **Contents** on wider screens. It returns to the last block read. Opening a card or a passage preview keeps that place.

Use the chapter part `Mastery` to begin the reference section. Looking up a topic there leaves the previous reading position in Fundamentals intact. A guide without that boundary keeps a place throughout. Keep chapter, section and block IDs stable across edits so a returning reader can resume. If an edit removes a saved block, the link falls back to its section or chapter.

Reading position stays in the current browser's local storage, keyed by guide title. Guides with the same title on one site share this key. If storage is blocked, the link still works during the current visit. The bookmark does not sync to another device.

An author can also put `--guide-ydk` in the same rule, with the public YDK file encoded as a quoted base64 string. The file is embedded in the export. Check the creator line and only include material meant for readers. The **Deck file** link appears if the Main, Extra and Side IDs and copy counts match the first grouped list. Changing a card can hide that link. Replace or remove the old file before publishing again.

The native reader retains its controls, notes and checklists. Desktop can animate a poster with a depth map. Android uses the poster. **Open guide** shows the interactive edition including CSS, component scripts and the full tuner. PDF and slides retain the print layout.

The artwork setting controls the cover. Card pictures in the chapters come from the deck and card library. Before publishing, use **Open guide** and follow a contents link. Check the thumbnails in the text, the square artwork beside card entries and the labels above callouts. A `note` callout reads **Note**.

## Styling

Use **Home elements** for text and a quoted class attribute. For example, `<p class="caption">Tournament notes</p>` adds a paragraph under the index. **Custom CSS** is scoped to `#landing`. Try the following.

```css
.home-extras .caption { font-weight: 500 }
.illustration .guide-art { max-width: 100% }
@media (max-width: 799px) {
  .intro .lede { max-width: 26ch }
}
```

Other hooks include `#cover-title`, `.deck`, `.tagline`, `#tag-value`, `#tag-text` and `#cover-contents`. The main page accepts static elements only. Keep styles and scripts for the illustration inside its component.

### Cover placeholder

An illustration can show a placeholder while the HTML page receives the artwork. Draw it with
`.illustration::before` in the home CSS so it can paint before the sandbox starts. For example,
this small circle stays still with reduced motion and otherwise pulses until the artwork is ready.

```css
.illustration { position:relative }
.illustration::before {
  content:""; position:absolute; inset:0; margin:auto; width:32px; height:32px;
  pointer-events:none; border-radius:50%; background:#ccc;
}
@media screen and (prefers-reduced-motion:no-preference) {
  .illustration:has(> #guide-component)::before {
    --guide-pulse-strength:.37;
    animation:guide-cover-pulse 4.5s cubic-bezier(.3642,0,.6358,1) infinite;
  }
}
.illustration:has(> #guide-component[data-art-painted])::before { display:none; animation:none }
```

Call `window.guideArtworkReady?.()` inside the component when the selected image has decoded
or a canvas has drawn its first frame. Only the artwork frame can set this marker. If the component
fades in over the placeholder, pause its animation instead of hiding it immediately. The built-in
pulse reduces opacity by up to 70% at strength 1. Custom CSS still cannot define keyframes.

## Artwork and code

Choose **Custom art**. Import a PNG, WebP, JPEG, HTML file or ZIP. You can also paste a complete HTML fragment with CSS and JavaScript in the component field. Inline code takes precedence over the ZIP's index.html. For example, with a pack that contains portrait.png, this makes a self-contained interactive cover.

```html
<style>
  img { width:100%; height:100%; object-fit:contain }
</style>
<img src="portrait.png" alt="Cover">
<script>
  const image = document.querySelector('img')
  image.onpointermove = e => {
    image.style.filter = 'brightness(' + (1 + 0.1 * e.clientX / innerWidth) + ')'
  }
  image.onpointerleave = () => image.style.filter = ''
</script>
```

A ZIP can include the following files.

- **index.html** runs in the artwork area. Use local relative paths for scripts, styles, images and fonts. Bundle module dependencies before import. In scripts use `asset("images/portrait.png")` to get a data URL, or `fetch(asset("surface.frag"))` to read a shader.
- **poster.webp**, **poster.png** or **poster.jpg** supplies the native still frame. **depth.png** adds a registered depth field for desktop motion.
- **tuner.html** adds an optional editor. Read `window.guideFinish` for this design's JSON. From a button handler call `window.guidePreview(settings)` to see the cover with draft settings. Copy the JSON into Guide design and save to persist it.

The frame runs with scripts in an isolated origin. It has no app bridge or access to the host DOM. Supply dependencies locally. Packs are limited to 24 MiB compressed, 40 MiB expanded and 128 entries. Use a separate folder for material intended to travel with the design.

## Full-screen effects

The interactive HTML preview, export and published guide support an optional `viewport/index.html` in the same ZIP. The native reader continues to show the poster. Keep all effect assets under `viewport/` with paths relative to that folder. This entry runs in its own transparent sandbox above the page. Ordinary effects let taps and scrolling reach the guide.

In the cover's `index.html`, send a tap from the artwork button. Use a fraction of the artwork width for the horizontal position. Keep drag gestures separate.

```js
button.addEventListener("click", event => {
  const x = event.detail ? event.clientX / innerWidth : 0.5
  parent.postMessage({ type: "guide-tap", x }, "*")
})
```

In `viewport/index.html`, expose the two handlers and signal readiness when the textures are loaded. This example assumes that `play` and `stop` belong to the artwork.

```js
window.GuideMotion = {
  tap(x) { play(x, GuideFX.getCount() + 1) },
  close() { stop(); GuideFX.modal(false); GuideFX.idle() }
}
GuideFX.ready()
```

The page passes `x` in viewport pixels. It keeps the tap count in the current browser when storage is available. `GuideFX.getCount()` returns the count before the current tap. Use `GuideFX.asset(name)` for packaged URLs. Call `GuideFX.idle()` when all animations have finished, including any overlapping ones.

To leave an illustration visible after a tap, set `GuideMotion.untilScroll = true` before calling `GuideFX.ready()`. Stop the animation loop when the scene settles and call `GuideFX.rest?.()` in place of `idle()`. A later tap can add to that scene. When the reader scrolls, the page fades the layer and calls `GuideMotion.close()`. Clear settled and moving objects there, keeping the reader's tap total intact. The artwork receives no scroll coordinates. Older readers retain their ten-second timeout.

For a brief takeover, call `GuideFX.modal(true)` immediately on a tap and `GuideFX.modal(false)` when done. The reader owns the close button, Escape, focus and a 16-second timeout. Repeated taps still reach the effect. Supply a reduced-motion alternative and handle early close.

For a film or other uninterrupted sequence, call `GuideFX.modal(true, {exclusive:true})` on the triggering tap. This pauses the tap count and locks scrolling while the film plays. A close button remains available throughout. When the sequence ends, call `GuideFX.modal(false)` and `GuideFX.idle()`. In `GuideMotion.close()`, stop playback and cancel pending callbacks so closing early returns to the same reading position.

On compatible touch devices the illustration can listen for messages from `parent` of type `guide-tilt`. The reader handles permission and sends normalized `x` and `y` offsets between −1 and 1 while the artwork is visible. Include a drag fallback.

### Automatic motion

Both the illustration and viewport should read `matchMedia("(prefers-reduced-motion: reduce)").matches` directly. Follow changes while the guide is open, cancel any effect still playing and use the new setting on the next gesture. No separate motion switch is needed.

With reduced motion, keep feedback visible for deliberate taps and drags. Avoid automatic tilt, large movements and camera effects. Otherwise use the regular animation. Test both settings, overlapping taps and a preference change during playback.

The reader ignores an idle or rest message posted before a newer tap. A pack should still cancel its own stale callbacks before they call `GuideFX.idle()` or `GuideFX.rest()`.

## A photo and links beside a paragraph

The connector can attach an optional photo and a row of links to a `text` block. Keep the paragraph’s existing ID when editing it.

```json
{
  "type": "text",
  "id": "author",
  "text": "I test these hands with friends at locals.",
  "imageAsset": "portrait.jpg",
  "imageAlt": "The author at a local tournament",
  "links": [{"label": "Results", "url": "https://example.org/results"}]
}
```

Add the PNG, JPEG or WebP to the root of the current custom artwork ZIP, keeping its cover files. Import the revised ZIP and select it for the guide. Use the exact filename, including case. The native app and interactive HTML skip missing images and show the text and HTTPS links. A writing pass keeps these fields. To remove a photo from a published pack, remove the file from the ZIP too.

## Storage and sharing

Master Tool keeps each imported pack in `guide-art/<sha256>.zip` and stores its digest in the guide. When you enable a custom home and sync the guide, the selected pack travels through your sync store. Unused imports stay on this device. A receiving device checks the digest and validates the archive before installing it. If the guide arrives before its artwork, sync the source device and then the receiving device again. You can also use the pack export and import controls to transfer it manually.

A standalone HTML export or a published web guide carries copies of the selected artwork and component assets. Only include files you want those readers to receive.

The connector can use `reader_guide` with `action: "read_home"` to read a design, then `action: "set_front"` with `home` to change selected fields. It can reference the id of a previously imported pack. The following example makes an inline component without a pack.

```json
{
  "action": "set_front",
  "home": {
    "enabled": true,
    "artwork": "custom",
    "desktopSize": "large",
    "mobileSize": "medium",
    "component": "<style>body{display:grid;place-items:center}</style><strong>First turn</strong>",
    "assetId": ""
  }
}
```

Omitting a home field keeps it unchanged. Setting `finish` replaces the component settings object. To clear the design, use `action: "set_front"` with `reset_home: true`. Standard guides continue using the original layout.

## Guide updates

A site can keep a history of significant changes at `/updates/`, separate from the book. Add an ordinary public link
labelled **Guide updates** to an existing text block such as Start here. Use the site's full HTTPS address ending in
`/updates/`. The shared Kotlin and Rust home template promotes that link to **Updates** next to Contents and adds
a return path in the footer. It does so only on the matching origin. Other sites, previews and older apps keep the
ordinary text link. No new book field, request or publish permission is involved. Where the header has no room for it (a phone's page
at 200 %), or a reference's way back is in its place, only the footer has it.

For a small unread marker, a site may include a `guide-edition` meta tag with the latest public entry's stable
`YYYY-MM-DD/slug`. The first visit establishes a baseline in local storage. Opening the site's history should set
`guide:updates:last-seen` to the latest edition. No marker appears without the tag or if storage is blocked.

Keep the history with the published site. Use permanent section IDs for links and keep drafts and test notes out
of the repository. A new list, matchup, ruling or correction deserves a note when it changes a play or a decision.
Publish the guide changes before announcing them. A typo or a fresh HTML export leaves the edition unchanged.
