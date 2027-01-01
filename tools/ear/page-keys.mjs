// Which keys the Lounge's page was given and what had the focus as each came, asked of the browser itself: a reader may keep a key.
//
//   node tools/ear/page-keys.mjs <the browser's debugging port> <file>      (Node 22 or newer; it ends with the browser)
import { appendFileSync } from 'node:fs';
const [port, file] = process.argv.slice(2);
const wait = ms => new Promise(done => setTimeout(done, ms));
const says = line => appendFileSync(file, `${new Date().toISOString().slice(11, 23)} ${line}\n`);
let page;
for (let i = 0; i < 60 && !page; i++) {
  page = await fetch(`http://127.0.0.1:${port}/json`).then(r => r.json()).then(all => all.find(t => t.type === 'page'), () => null);
  if (!page) await wait(1000);
}
if (!page) { says('the browser answers on no port'); process.exit(1); }
const at = new WebSocket(page.webSocketDebuggerUrl);
let id = 0;
const ask = (method, params) => at.send(JSON.stringify({ id: ++id, method, params }));
// Before the page's own listeners, and after them: whether it took the key, and where the focus went.
const listens = `(() => {
  if (window.earKeys) return; window.earKeys = true;
  const called = e => e ? [e.tagName, e.id, e.getAttribute && e.getAttribute('aria-label')].filter(Boolean).join(' ').slice(0, 90) : 'nothing';
  // A letter alone: what a passcode is made of is nobody's to read.
  const name = k => k.length > 1 ? k : 'a letter';
  addEventListener('keydown', e => {
    const from = called(document.activeElement), key = [e.ctrlKey && 'Ctrl', e.shiftKey && 'Shift', name(e.key)].filter(Boolean).join(' ');
    setTimeout(() => earTells(key + ' | ' + from + ' | ' + (e.defaultPrevented ? 'taken' : 'left') + ' | ' + called(document.activeElement)), 150);
  }, true);
})()`;
at.onopen = () => {
  ask('Runtime.enable');
  ask('Runtime.addBinding', { name: 'earTells' });
  ask('Runtime.evaluate', { expression: listens });
  says('listening');
};
at.onmessage = ({ data }) => { const told = JSON.parse(data); if (told.method === 'Runtime.bindingCalled') says(told.params.payload); };
at.onclose = () => process.exit(0);
at.onerror = () => process.exit(0);
