# The list of names, lines 1421 to 1899, read again

`docs/rust/start/unnamed.txt` from `neue/duel` to `neue/world` at `07508fd90a`: 479 lines, about 900 names. Each declaration's own
words were read, every sentence Kotlin says there was looked for in Rust, and each thing a person does or that is stored was found in
its Rust file. A name that is a step of its own file had a glance. Nothing was run on a phone or by hand: this is reading.

## What Rust does not do, the most missed first

1. **Long warnings go away too soon.** `App::note` stands 6 seconds whatever it says. Kotlin gives these 10 to 30:
   - a deck's groups that did not read and where they are kept, said once (`library.rs:620` and `:627`; 30);
   - settings that could not be kept (`neue-host/lib.rs:1854`; 20);
   - a damaged copy in the sync folder and which file to delete (`sync/centre.rs:621`; 30);
   - sync refused for its address (`sync/centre.rs:689`; 30);
   - a guide still up on the site though its deck is gone (`site.rs:313`, `:332`, `:344`; 12);
   - a Lounge passcode that was not kept (`lounge/center.rs:632`; 10).
2. **Sync over plain `http` to the internet, that worked before an update**: Rust says only that the address is unprotected. Kotlin says
   that sync has stopped, where to change it, that a server at home may be given by its number or `.local` name, and that nothing is lost.
3. **A picture dragged in from a browser as a link**, onto a card, a slide or Ai's panel. Known (LATER 15): copying and pasting works.
4. **A show, a PDF or a video begun before the art library is in** asks for no originals first, so a large card may be its small picture.
5. **The log's minute line does not name the faces on screen.** Nobody but who reads the log for a slow night.

## The list

`unnamed.patch` mends four reasons that were wrong (`LiveFaces`, `fetchPicture` and `imageSource`, `wantArt`, `toldNotEncrypted`). It
applies to the line's tip. It is not on the list's own file, which is not this branch's to change.
