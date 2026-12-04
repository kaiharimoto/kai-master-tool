# Release notes fragment — your guide on your own site (`claude/lucid-franklin-yc4auk`)

*Ships in **neue-v1.2.15** / **v1.4.92** with the guide's new look; the coordinating session folds it into that release's
notes.* `NEUE.md` §4φ.

## New: put the guide you choose on your own site

- **Publish** in the reader's guide puts that guide on your site, such as labrynth.info, in place of the one there. The site
  shows one guide at a time.
- **Before anything goes up, a dialog says:**
  - where it goes and what it replaces;
  - what goes up: every chapter as the reader shows it, and every card in the artwork you chose, as one page;
  - what stays here: your notes and highlights, and Heavy Swarm's chapters;
  - that anyone with the address can read it.
- **Settings › Your site** sets it up:
  - the GitHub repository your host builds from, and its branch;
  - a token for that one repository, with Contents: read and write;
  - **Update**, which says when the guide has changed since it went up;
  - **Take down**, which puts a short "The guide is on its way" page back.
- **Only your click** puts a guide up, updates it or takes it down. Ai can't, and no key or command does.
- Deleting a deck takes its guide off your site.

## Stored data
- A new file, `<data>/site/site.json`, holds where the guide goes and which one is up. It stays on this device: never
  synced, never in a backup.
- The token is kept with the app's other secrets.
- Preferences, the schema and the deck file are unchanged.
