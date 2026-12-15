// Functional test for the diagnostics toggle in rust/index.html.
//
//   npm install jsdom
//   node tests/test-diag-toggle.js
//
// The page's module script imports wasm, which cannot run here, so we execute
// only the inline diagnostic script, which is the code under test.
const fs = require('fs');
const { JSDOM } = require('jsdom');

const html = fs.readFileSync(
  require('path').join(__dirname, '..', 'rust', 'index.html'), 'utf8');
const inline = html.match(/<script>([\s\S]*?)<\/script>/)[1];

function run(search) {
  const dom = new JSDOM(
    '<body><div id="spinner"></div><canvas id="canvas" tabindex="0"></canvas>' +
    '<div id="dbg">probe: waiting</div><style id="nudge"></style></body>',
    { url: 'http://127.0.0.1:8000/' + search, pretendToBeVisual: true, runScripts: 'outside-only' });
  const { window } = dom;
  window.HTMLCanvasElement.prototype.getContext = () => null;
  const errs = [];
  window.addEventListener('error', (e) => errs.push(String(e.message)));
  try {
    window.eval(inline);
  } catch (e) {
    errs.push('THROW ' + e.message);
  }
  const dbg = window.document.getElementById('dbg');
  const off = () => dbg.classList.contains('off');
  const key = (k) => window.document.defaultView.dispatchEvent(
    new window.KeyboardEvent('keydown', { key: k, bubbles: true }));
  return { off, key, dbg, errs, window };
}

let pass = 0, fail = 0;
function check(name, got, want) {
  const ok = got === want;
  ok ? pass++ : fail++;
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}  got=${got} want=${want}`);
}

console.log('--- default (no query) ---');
let t = run('');
check('hidden by default', t.off(), true);
check('no script errors', t.errs.length, 0);

console.log('--- press d -> show ---');
t.key('d');
check('visible after d', t.off(), false);
check('panel has content', t.dbg.textContent.length > 0, true);

console.log('--- press d again -> hide ---');
t.key('d');
check('hidden after second d', t.off(), true);

console.log('--- collection continues while hidden ---');
const before = t.dbg.textContent;
for (let i = 0; i < 3; i++) t.key('p');   // SAMPLE events, recorded into evLines
t.key('d');
check('history restored on re-show', t.dbg.textContent.length > before.length, true);
check('SAMPLE lines present', /SAMPLE/.test(t.dbg.textContent), true);

console.log('--- ?diag=1 starts visible ---');
let v = run('?diag=1');
check('visible with ?diag=1', v.off(), false);
check('no errors with ?diag=1', v.errs.length, 0);

console.log('--- ?diag=0 stays hidden ---');
check('hidden with ?diag=0', run('?diag=0').off(), true);

console.log('--- ?nowrap&diag=1 works with other flags ---');
check('visible with ?nowrap&diag=1', run('?nowrap&diag=1').off(), false);

console.log('--- existing keys still work (n nudges, d does not) ---');
let n = run('?diag=1');
n.key('n');
check('nudge applied', n.window.document.getElementById('nudge').textContent.includes('calc'), true);

console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
