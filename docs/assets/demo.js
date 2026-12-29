// The keyboard illustration. KeyFix itself does not run here: each phrase replays what the real engine did with
// these keys (macOS layouts U.S., Hebrew and Russian installed). `fix` and `note` are keyed by keystroke number.
const PHRASES = {
  he: { from: 'en', keys: 'akuo nv bang ',
    fix: { 5: { back: 5, text: 'שלום ', to: 'he', note: 'akuo is not a word, but the same keys spell שלום. KeyFix retypes it and switches to Hebrew.' } },
    end: 'The layout is already Hebrew, so the rest comes out right as you type.' },
  en: { from: 'he', keys: 'so what do you think ',
    note: { 3: 'דם is a real Hebrew word, so KeyFix leaves it alone for now.' },
    fix: { 8: { back: 8, text: 'so what ', to: 'en', note: 'The second word settles it. KeyFix goes back and fixes both.' } },
    end: 'The layout is already English, so the rest comes out right as you type.' },
  ru: { from: 'en', keys: 'ghbdtn rfr ltkf ',
    fix: { 7: { back: 7, text: 'привет ', to: 'ru', note: 'The same keys spell привет. KeyFix retypes it and switches to Russian.' } },
    end: 'The layout is already Russian, so the rest comes out right as you type.' },
  mix: { from: 'en', keys: 'see you at the office njr ccuer ',
    note: { 26: 'Changing words in the middle of a line takes more evidence, so KeyFix waits for one more.' },
    fix: { 32: { back: 10, text: 'מחר בבוקר ', to: 'he', note: 'Only the two wrong words are retyped. The English before them stays.' } },
    end: 'Only the two wrong words are retyped. The English before them stays.' },
};
const COLUMN = { en: 0, he: 1, ru: 2 };

const demo = document.querySelector('.demo');
const typed = demo.querySelector('.typed'), note = demo.querySelector('.note'), space = demo.querySelector('.space');
const picks = [...demo.querySelectorAll('[data-phrase]')], stop = demo.querySelector('.stop');
const caps = Object.fromEntries([...demo.querySelectorAll('[data-k]')].map(c => [c.dataset.k, c]));
const calm = matchMedia('(prefers-reduced-motion: reduce)');

let phrase, pos, text, layout, fresh, timer, waiting, running;

const legend = k => k === ' ' ? ' ' : caps[k].children[COLUMN[layout]].textContent;
const nextIsDecision = () => phrase.fix[pos + 1] || phrase.note?.[pos + 1];

function draw() {
  demo.dataset.layout = layout;
  // a text field takes its direction from the first letter in it
  typed.dir = /^\P{L}*\p{Script=Hebrew}/u.test(text) ? 'rtl' : 'ltr';
  const caret = Object.assign(document.createElement('span'), { className: 'caret' });
  if (fresh) {
    const mark = document.createElement('mark');
    mark.textContent = fresh.trimEnd();
    typed.replaceChildren(text.slice(0, -fresh.length), mark, ' ', caret);
  } else typed.replaceChildren(text, caret);
  space.classList.toggle('ready', !!waiting);
  space.firstElementChild.textContent = waiting ? 'press space' : running ? 'space' : 'play again';
  stop.style.visibility = running ? '' : 'hidden'; // the space key plays again
}

/** one keystroke; returns how long to wait before the next */
function press() {
  const k = phrase.keys[pos++], fix = phrase.fix[pos], said = fix?.note ?? phrase.note?.[pos];
  const cap = k === ' ' ? space : caps[k];
  if (!calm.matches) { cap.classList.add('down'); setTimeout(() => cap.classList.remove('down'), 110); }
  waiting = false;
  fresh = '';
  text += legend(k);
  if (fix) { text = text.slice(0, -fix.back) + fix.text; layout = fix.to; fresh = fix.text; }
  if (said) note.textContent = said;
  if (pos === phrase.keys.length) { running = false; note.textContent = phrase.end; }
  return fix ? 2600 : said ? 2400 : k === ' ' ? 200 : 135;
}

function tick() {
  if (!running) return draw();
  if (calm.matches) { // no animation: type the first word at once, then one word for every press of space
    while (phrase.keys[pos] !== ' ') press();
    waiting = true;
  } else if (nextIsDecision() && !waiting) { // hold on the space that matters, then press it if nobody does
    waiting = true;
    timer = setTimeout(tick, 2600);
  } else timer = setTimeout(tick, press());
  draw();
}

function play(name) {
  clearTimeout(timer);
  phrase = PHRASES[name];
  [pos, text, layout, fresh, waiting, running] = [0, '', phrase.from, '', false, true];
  picks.forEach(b => b.setAttribute('aria-pressed', b.dataset.phrase === name));
  note.textContent = phrase.from === 'he' ? 'You mean to write English, but the Hebrew layout is on.'
    : name === 'mix' ? 'You start in English, then forget to switch.'
    : `You mean to write ${name === 'he' ? 'Hebrew' : 'Russian'}, but the English layout is on.`;
  draw();
  timer = setTimeout(tick, calm.matches ? 0 : 700);
}
const current = () => picks.find(b => b.getAttribute('aria-pressed') === 'true').dataset.phrase;

picks.forEach(b => b.addEventListener('click', () => play(b.dataset.phrase)));
space.addEventListener('click', () => {
  if (!running) return play(current());
  if (!waiting) return;
  clearTimeout(timer);
  if (calm.matches) {
    while (phrase.keys[pos] !== ' ') press();
    press();
    waiting = running;
  } else timer = setTimeout(tick, press());
  draw();
});
stop.addEventListener('click', () => {
  clearTimeout(timer);
  running = waiting = false;
  draw();
  space.focus({ preventScroll: true });
});

document.querySelectorAll('.copy').forEach(b => b.addEventListener('click', async () => {
  const code = b.previousElementSibling.textContent;
  try { await navigator.clipboard.writeText(code); b.textContent = 'Copied'; }
  catch { b.textContent = 'Copying is blocked here, select the text instead'; }
  setTimeout(() => { b.textContent = 'Copy commands'; }, 2000);
}));

play('he');
