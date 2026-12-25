// Two friends and a watcher at the Rust app's Lounge, each in a browser of their own (tools/lounge/walk-rust.sh): Chromium, or $ENGINE.
//
//   node walk-rust.js <url> <shots dir> <Rin's cards, by spaces> <Ash's cards>
//
// Rin and Ash come in, paste a deck each, sit down, throw and play; Kim looks on. Rin's connection is cut, and she has to come
// back to her seat by herself. Every word the door sends is read: neither friend is ever told a card of the other's that was not
// shown, and the watcher is told both hands. The two decks share no card, so a passcode says whose it is.
// The clicks are where the page draws things at 1280 by 800.
'use strict';
const engine = process.env.ENGINE || 'chromium', browsers = require('playwright');
const [url, shots, rins, ashs] = process.argv.slice(2);
const code = ids => {
  const all = Buffer.alloc(ids.length * 4);
  ids.forEach((id, i) => all.writeUInt32LE(id, i * 4));
  return `ydke://${all.toString('base64')}!!!`;
};
const fail = why => { console.log(`FAILED: ${why}`); process.exitCode = 1; };

(async () => {
  const browser = await browsers[engine].launch();
  const wait = ms => new Promise(done => setTimeout(done, ms));
  const comes = async (nick, cards) => {
    const page = await (await browser.newContext({ viewport: { width: 1280, height: 800 }, locale: 'en-US' })).newPage();
    const one = { nick, page, told: [], sockets: [], shot: name => page.screenshot({ path: `${shots}/${name}.png` }) };
    page.on('pageerror', e => fail(`${nick}'s page: ${e.message}`));
    page.on('console', m => { if (m.type() === 'error' && !/401|Viewport argument key/.test(m.text())) fail(`${nick}'s page said: ${m.text()}`); });
    await page.routeWebSocket(/\/ws$/, ws => {
      const door = ws.connectToServer();
      door.onMessage(text => { one.told.push(String(text)); ws.send(text); });
      one.sockets.push([ws, door]);
    });
    await page.goto(url);
    await page.waitForFunction(() => document.getElementById('loading').hidden, null, { timeout: 60000 });
    await wait(1000);
    if (nick === 'Rin') await one.shot('1-passcode');
    await page.keyboard.type('made-up-night');
    await page.keyboard.press('Enter');
    await wait(3000);
    await page.keyboard.type(nick);
    await page.keyboard.press('Enter');
    await wait(1500);
    if (cards) {
      await page.mouse.click(1240, 24);
      await wait(400);
      await page.mouse.click(88, 204);
      await page.keyboard.type(code(cards));
      await page.mouse.click(473, 204);
      await wait(1000);
      if (nick === 'Rin') await one.shot('2-decks');
      await page.mouse.click(1178, 24);
      await wait(400);
    }
    await page.mouse.click(1222, 162);
    await wait(800);
    return one;
  };
  const [first, second] = [rins, ashs].map(all => all.split(' ').map(Number));
  const rin = await comes('Rin', first), ash = await comes('Ash', second), kim = await comes('Kim');
  await rin.shot('3-room');
  // The seats, and then each friend's own deck under them.
  await rin.page.mouse.click(1238, 234);
  await wait(800);
  await ash.page.mouse.click(1238, 298);
  await wait(800);
  await rin.shot('4-seated');
  await rin.page.mouse.click(1235, 380);
  await wait(500);
  await ash.page.mouse.click(1235, 380);
  await wait(4000);
  await rin.shot('5-table');
  // Both throw; a tie is thrown again. Whoever wins goes first.
  for (let i = 0; i < 12; i++) {
    for (const one of [rin, ash]) await one.page.keyboard.press('Shift+R');
    await wait(3500);
    // Said, not clicked: the panel stands wherever the dice did not land.
    for (const one of [rin, ash]) {
      await one.page.keyboard.press('/');
      await wait(300);
      await one.page.keyboard.type('go first');
      await one.page.keyboard.press('Enter');
      await wait(300);
      await one.page.keyboard.press('Escape');
    }
    await wait(1200);
    if (rin.told.some(text => text.includes('goFirst') || /goes? first/.test(text)) || i > 2) break;
  }
  // A card drawn glides, so the watcher's page is drawn many times over.
  await kim.page.evaluate(() => { const frame = window.Module._frame; window.took = []; window.when = []; window.Module._frame = now => { const at = performance.now(), drawn = frame(now); if (drawn) { window.took.push(performance.now() - at); window.when.push(at); } return drawn; }; });
  await rin.page.keyboard.press('d');
  await wait(1500);
  await rin.shot('6-drew');
  await ash.shot('6-ash');
  await kim.shot('6-kim');
  const [took, when] = await kim.page.evaluate(() => [window.took, window.when]);
  const lasted = took.length ? Math.round(when.at(-1) - when[0]) : 0;
  console.log(`a glide on Kim's page: ${took.length} frames, in ms ${took.map(Math.round).join(' ')}, over ${lasted} ms`);
  // How many depends on how fast the machine draws; that it is drawn on the way, over the time a glide takes, does not.
  if (took.length < 5 && !(took.length > 2 && lasted >= 100)) fail(`the card did not glide: ${took.length} frames over ${lasted} ms`);
  const heard = rin.told.length;
  for (const [page, door] of rin.sockets.splice(0)) { await door.close(); await page.close({ code: 1006 }).catch(() => page.close()); }
  await wait(300);
  await rin.shot('7-dropped');
  await wait(5000);
  await rin.shot('8-back');
  if (rin.told.length === heard) fail('Rin did not come back by herself');
  const names = (one, ids) => ids.filter(id => one.told.some(text => new RegExp(`\\b${id}\\b`).test(text)));
  if (names(ash, first).length) fail(`Ash was told of Rin's ${names(ash, first)}`);
  if (names(rin, second).length) fail(`Rin was told of Ash's ${names(rin, second)}`);
  if (!names(rin, first).length || !names(ash, second).length) fail('nobody was told their own hand');
  if (!names(kim, first).length || !names(kim, second).length) fail('the watcher was not told both hands');
  console.log(`told: Rin ${rin.told.length}, Ash ${ash.told.length}, Kim ${kim.told.length} messages`);
  await browser.close();
})();
