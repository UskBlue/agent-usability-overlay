// Runs in the gallery page itself, in a browser without a window. See page.rs.
const said = [], is = (what, a, b) => { if (JSON.stringify(a) !== JSON.stringify(b)) said.push(`${what}: ${JSON.stringify(a)} is not ${JSON.stringify(b)}`) };
const el = id => document.getElementById(id), hit = id => el(id).click(), all = q => [...document.querySelectorAll(q)];
const type = (id, words) => { el(id).focus(); el(id).value = words; el(id).dispatchEvent(new Event('input', { bubbles: true })) };
const isMinimal = LOOK === 'Minimal';
const tab = name => all('.tabs button').find(b => b.textContent.startsWith(name)).click();
const names = () => all('.order b').map(b => b.textContent);
let copied = '';
const leftToClaude = async () => { await el('send').onclick(); is('no order of its own', [copied.includes('"build":[{'), /"(at|go)":/.test(copied), !!el('sensible')], [true, false, false]) };
Object.defineProperty(navigator, 'clipboard', { value: { writeText: async words => { copied = words } } });
addEventListener('load', async () => {
  try {
    const boxes = all('article .say');
    is('a comment box on every card', [boxes.length, boxes.every(b => b.getBoundingClientRect().height > 20 && getComputedStyle(b).visibility === 'visible')], [6, true]);
    is('drawings and mixing', [all('article svg').length, !!el('mix-1'), all('.tabs button').some(b => b.textContent.startsWith('This or that'))], isMinimal ? [0, false, false] : [6, true, true]);
    is('only its own look', [document.body.className, !!el('look'), !!el('next')], [LOOK === 'Slides' ? 'Slides' : '', false, LOOK === 'Slides']);
    is('it fits the window', document.documentElement.scrollWidth <= innerWidth, true);
    type('note-1', 'on the first'); type('note-4', 'not picked, <b>but</b> "noted"');
    is('told below', el('count').textContent, '2 with a comment');
    hit('yes-1'); hit('yes-3'); hit('ask-5'); hit('no-6');
    if (!isMinimal) {
    hit('mix-2'); hit('mix-4');
    is('ready for a comment on the mix', document.activeElement.id, 'mixnote-0');
    type('mixnote-0', 'both');
    hit('mix-4'); hit('mix-2');
    is('the same mix only once', all('.pile').length, 1);
    }
    is('what was typed stays', [el('note-1').value, el('note-4').value], ['on the first', 'not picked, <b>but</b> "noted"']);
    // Drawn again while someone types.
    el('note-1').focus(); el('note-1').setSelectionRange(2, 2); hit('five'); hit('undo');
    is('the cursor stays', [document.activeElement.id, el('note-1').selectionStart], ['note-1', 2]);

    if (isMinimal) {
      tab('Build order');
      is('all that was chosen is there', names(), ['Third', 'First', 'Fifth']);
      await leftToClaude();
      hit('up-e5');
      is('moved', names(), ['1. Third', '2. Fifth', '3. First']);
      type('note-3', 'said here');
      await el('send').onclick();
      await new Promise(r => setTimeout(r, 50));
      return;
    }
    tab('Build order');
    is('all that was chosen is there', names(), ['Third', 'First', 'Mix: Second + Fourth', 'Fifth']);
    await leftToClaude();
    is('its number too', all('.tabs button').find(b => b.textContent.startsWith('Build order')).textContent, 'Build order (4)');
    is('a comment on each', all('.order .say').map(b => b.value), ['', 'on the first', 'both', '']);
    is('the ends', [el('up-b3').disabled, el('down-b3').disabled, el('down-e5').disabled], [true, false, true]);
    hit('up-e5'); hit('up-m2.4'); hit('up-m2.4');
    is('moved', names(), ['1. Third', '2. Mix: Second + Fourth', '3. First', '4. Fifth']);
    const data = new DataTransfer(), drag = (on, kind) => on.dispatchEvent(new DragEvent(kind, { bubbles: true, cancelable: true, dataTransfer: data })), row = k => document.querySelector(`[data-k="${k}"]`);
    const pull = (a, b) => { drag(row(a).querySelector('.grip'), 'dragstart'); drag(row(b), 'dragover'); drag(row(b), 'drop'); drag(document.body, 'dragend') };
    pull('e5', 'b3');
    is('dragged up', names(), ['1. Fifth', '2. Third', '3. Mix: Second + Fourth', '4. First']);
    pull('b3', 'b1');
    is('dragged down', names(), ['1. Fifth', '2. Mix: Second + Fourth', '3. First', '4. Third']);
    type('note-3', 'said here'); hit('undo');
    is('undone, but no comment is lost', [names()[1], el('note-3').value], ['2. Third', 'said here']);
    await el('send').onclick();
    await new Promise(r => setTimeout(r, 50));
  } catch (e) { said.push(String(e.stack)) } finally {
  document.body.innerHTML = '<pre id="said"></pre><pre id="copied"></pre>';
  el('said').textContent = said.join('\n') || 'fine'; el('copied').textContent = btoa(unescape(encodeURIComponent(copied)));
  }
});
