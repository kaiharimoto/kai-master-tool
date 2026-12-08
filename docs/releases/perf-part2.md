# Release notes fragment — the performance work, part two (`claude/perf`)

*Desktop and APK unless a line says otherwise. `docs/PERFORMANCE.md` §2.*

## Quieter when nobody is looking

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
