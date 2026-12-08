# Release notes fragment — the performance work, part two (`claude/perf`)

*Desktop and APK unless a line says otherwise. `docs/PERFORMANCE.md` §2.*

## Quieter when nobody is looking

- **The window rests after you leave it, on the Builder too.** When the mouse left Neue's window in the middle of the
  cursor's little snap onto a card or button, the cursor kept redrawing the whole window at every refresh of the display
  until the mouse came back: on a 240 Hz monitor, 240 times a second all night, minimised too. It now stops as soon as the
  mouse is out. Fixes the "Chessy never rests" report of 1.2.20; it was never her.
- **A minimised Neue draws nothing.** While the window is down in the taskbar it no longer draws at all, whatever is going
  on; Ai's work, a crew or a study carry on, and the window shows everything that happened the moment it comes back up.
  (Windows and Linux. On the Mac: not measured.)
- **Ai's work no longer keeps the faces moving with nobody there.** Ai and Chessy hold still a minute after you last touch
  the app, or as soon as the window is in the background, even while Ai works through a crew or a study overnight. The work
  itself still shows as it happens: words, tool lines and status. Before, work kept them moving for ten minutes more.
- **Zen holds still when you are not looking.** The floating deck stops where it is when you switch to another window,
  minimise Neue, lock the computer, or leave it ten minutes untouched, and floats on from the same place as soon as you
  come back. While you watch it, it floats exactly as before.
- **Chessy's room, her gift drawer and Ai's waiting ring in World rest too.** Like the faces since 1.2.19, they hold the
  frame they last drew once nobody has touched the app for a minute (her room: ten minutes) or the window is in the
  background, and carry on from there when you come back.
- **Chessy's copies stand still while they stand still.** A copy beside the work Ai is doing redrew the whole window every
  frame for as long as the tool ran, all night under a crew. It now draws only while she blinks in or out.
- **Ai's face no longer redraws the window as the mouse moves.** Its eyes still follow the pointer, at the face's own
  calm pace; before, every move made the whole window repaint for the face for most of a second.
- **An open gift no longer keeps the window busy.** A gift with a picture on it (a card, a photo, a note), shown in the gift
  drawer or out in Chessy's room, made the whole window redraw at every refresh for as long as it was shown. It now draws
  only when something changes.
- **Chessy's takeover lets the window rest once it has played.** When the takeover reached Ai's question (Keep Chessy or
  Switch back), the window went on redrawing at every refresh until someone answered: all night if a crew's fifth reply set
  it off with nobody there. Everything on it holds still while the question waits, and it waits as long as before.
- **A new install's art download lets the window rest.** While Neue fetches its library of full-size card art the first
  time (about 2 GB), it told the window about every few pictures that arrived, a whole redraw five times a second even with
  nobody there. The download carries on as before; the cards show what arrived as soon as you are back.
