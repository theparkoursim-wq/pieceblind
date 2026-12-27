import { piece } from './pieces.js';
import { Scene, letters } from './scene.js';
import { words } from './words.js';

const $ = (id) => document.getElementById(id);
const START = 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1';
const OPERA = 'e2e4 e7e5 g1f3 d7d6 d2d4 c8g4 d4e5 g4f3 d1f3 d6e5 f1c4 g8f6 f3b3 d8e7 b1c3 c7c6 c1g5 b7b5 c3b5 c6b5 c4b5 b8d7 e1c1 a8d8 d1d7 d8d7 h1d1 e7e6 b5d7 f6d7 b3b8 d7b8 d1d8'.split(' ');
const LADDER = '2k5/8/8/7R/8/8/3p2R1/1K6 w - - 0 1';
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const name = (s) => 'abcdefgh'[s % 8] + ((s >> 3) + 1);

// ---- the two workers
class Rust {
  constructor(heard) {
    this.worker = new Worker('worker.js');
    this.open = new Map();
    this.id = 0;
    this.worker.onmessage = ({ data }) => {
      heard?.(data);
      if (data.id) { this.open.get(data.id)(data); this.open.delete(data.id); }
    };
  }
  ask(job, more = {}, move = []) {
    const id = ++this.id;
    return new Promise((r) => { this.open.set(id, r); this.worker.postMessage({ id, job, ...more }, move); });
  }
}
const eye = new Rust();
let question = 0, thought = null;
const brain = new Rust((m) => { if (m.thought && m.n === question) { thought = m.thought; advise(); } });

// ---- what is on screen
let language = 'en', t = words.en;
let mode = '', run = 0, game = null, eyeInfo = null, corners = [], digits = '';
const scene = new Scene();
const english = {};
document.querySelectorAll('[data-t]').forEach((e) => { english[e.dataset.t] = e.innerHTML; });

$('dots').innerHTML = '<i></i>'.repeat(64);
$('board').innerHTML = Array.from({ length: 64 }, (_, i) => `<div class="${(i + (i >> 3)) % 2 ? 'd' : ''}"></div>`).join('');
const cell = (box, s) => $(box).children[(7 - (s >> 3)) * 8 + s % 8];

function drawDots() {
  for (let s = 0; s < 64; s++) cell('dots', s).className = ['', 'w', 'b', 'h'][digits[s] ?? 0];
}
function drawBoard() {
  const men = letters(game.fen);
  const last = game.last ? [game.last.slice(0, 2), game.last.slice(2, 4)] : [];
  for (let s = 0; s < 64; s++) {
    const c = cell('board', s);
    c.innerHTML = men[s] && piece(men[s]);
    c.classList.toggle('last', last.includes(name(s)));
    c.classList.toggle('bad', game.news === 'lost' && game.squares.includes(s));
  }
  $('board').setAttribute('aria-label', game.fen);
}
const whiteToMove = () => game.fen.split(' ')[1] === 'w';
const over = () => game.legal.length === 0;

function tell() {
  const san = game.san, last = san.at(-1);
  $('news').textContent = over() ? (game.check ? t.mate(!whiteToMove()) : t.draw)
    : game.news === 'lost' ? t.lost(game.squares.slice(0, 6).map(name).join(', '))
    : game.news === 'back' ? t.back
    : !last ? (mode === 'play' ? t.yours : t.start)
    : game.news === 'moved' && game.plies > 1 ? t.many(game.plies, san.slice(-game.plies).join(' '), game.games)
    : (t[game.news] ?? t.moved)(last);
  const first = game.first;
  const items = [];
  for (let i = 0; i < san.length;) {
    const ply = i + first, n = (ply >> 1) + 1;
    if (ply % 2) items.push(`${n}… ${san[i++]}`);
    else { items.push(`${n}. ${san[i]} ${san[i + 1] ?? ''}`); i += 2; }
  }
  $('moves').innerHTML = items.map((m) => `<li>${m}</li>`).join('');
  $('promote').hidden = !(game.last?.length === 5 && mode === 'camera');
}

function arrows(list, numbered) {
  const p = (q) => [q.charCodeAt(0) - 96.5, 8.5 - q[1]];
  // Lists can revisit a square: later labels step aside.
  const used = {};
  $('arrows').innerHTML = list.map((m, i) => {
    const [x1, y1] = p(m), [x2, y2] = p(m.slice(2));
    const d = Math.hypot(x2 - x1, y2 - y1), ux = (x2 - x1) / d, uy = (y2 - y1) / d;
    const [ex, ey] = [x2 - ux * .3, y2 - uy * .3], k = numbered ? .07 : .1;
    const n = used[m.slice(2, 4)] = (used[m.slice(2, 4)] ?? -1) + 1;
    const [lx, ly] = [x2 + .24 - n * .42, y2 - .24];
    return `<g fill="#5d2a1a" opacity="${numbered ? 1 : .88}"><path d="M${x1 + ux * .25 - uy * k} ${y1 + uy * .25 + ux * k}L${ex - ux * .2 - uy * k} ${ey - uy * .2 + ux * k}l${-uy * .13} ${ux * .13}L${x2 - ux * .08} ${y2 - uy * .08}L${ex - ux * .2 + uy * (k + .13)} ${ey - uy * .2 - ux * (k + .13)}l${-uy * .13} ${ux * .13}L${x1 + ux * .25 + uy * k} ${y1 + uy * .25 - ux * k}z"/>`
      + (numbered ? `<circle cx="${lx}" cy="${ly}" r=".21" stroke="#fff" stroke-width=".04"/><text x="${lx}" y="${ly + .1}" fill="#fff" font-size=".29" font-weight="600" text-anchor="middle">${i + 1}</text>` : '') + '</g>';
  }).join('');
}

function advise() {
  const box = $('advice');
  $('score').textContent = '';
  if (over()) { box.innerHTML = ''; arrows([]); return; }
  if (!thought) { box.innerHTML = `<span style="color:var(--soft)">${t.thinking}</span>`; arrows([]); return; }
  $('score').textContent = thought.mate !== null ? t.mateIn(Math.abs(thought.mate)) : (thought.score > 0 ? '+' : '') + (thought.score / 100).toFixed(1);
  const who = whiteToMove() ? t.white : t.black;
  if (thought.premoves) {
    const men = letters(game.fen), list = thought.premoves;
    const side = thought.black ? t.black : t.white;
    // Follow our own pieces through the list to name them.
    box.innerHTML = t.pre(side, list.length) + '<div class="list">' + list.map(({ uci }, i) => {
      const at = (q) => q.charCodeAt(0) - 97 + (q[1] - 1) * 8;
      const man = men[at(uci)]; men[at(uci)] = ''; men[at(uci.slice(2))] = man;
      return `<span data-n="${i + 1}">${t.names[man.toLowerCase()]} ${uci.slice(0, 2)}–${uci.slice(2, 4)}</span>`;
    }).join('') + '</div>';
    arrows(list.map((m) => m.uci), true);
    return;
  }
  const [first, ...rest] = thought.line;
  if (!first) return;
  box.innerHTML = t.best(who, first.san) + (rest.length ? `<br><span style="color:var(--soft)">${t.then} ${rest.slice(0, 6).map((m) => m.san).join(' ')}</span>` : '');
  arrows([first.uci], false);
}

function show(state) {
  const known = game?.fen;
  const first = game?.first;
  game = state;
  if (first === undefined || !state.san.length) { const [, side, , , , full] = state.fen.split(' '); game.first = (full - 1) * 2 + (side === 'b'); }
  else game.first = first;
  drawBoard();
  if (state.fen !== known) {
    thought = null;
    question++;
    if (!over()) brain.ask('think', { fen: state.fen, past: state.past, n: question });
  }
  tell();
  advise();
}

// ---- pictures
const picture = $('picture').getContext('2d');
const small = Object.assign(document.createElement('canvas'), { width: 640, height: 480 }).getContext('2d', { willReadFrequently: true });
function grab() {
  if (mode === 'camera') {
    const v = $('video');
    if (!v.videoWidth) return null;
    const h = Math.round(640 * v.videoHeight / v.videoWidth);
    if (small.canvas.height !== h) { small.canvas.height = $('picture').height = h; $('picture').parentElement.style.aspectRatio = `640/${h}`; }
    small.drawImage(v, 0, 0, 640, h);
  } else small.drawImage(scene.draw(), 0, 0);
  return small.canvas;
}
function drawPicture() {
  const c = grab();
  if (!c) return;
  picture.drawImage(c, 0, 0);
  if (eyeInfo) {
    picture.strokeStyle = 'rgba(255,255,255,.55)'; picture.lineWidth = 1; picture.beginPath();
    const g = eyeInfo.grid;
    for (let i = 0; i < 9; i++) { picture.moveTo(...g[i * 9]); picture.lineTo(...g[i * 9 + 8]); picture.moveTo(...g[i]); picture.lineTo(...g[72 + i]); }
    picture.stroke();
  }
  corners.forEach(([x, y], i) => {
    picture.fillStyle = '#fbe1d1'; picture.strokeStyle = '#5d2a1a'; picture.lineWidth = 2;
    picture.beginPath(); picture.arc(x, y, 10, 0, 7); picture.fill(); picture.stroke();
    picture.fillStyle = '#5d2a1a'; picture.font = '600 13px sans-serif'; picture.textAlign = 'center'; picture.fillText(i + 1, x, y + 4.5);
  });
}
setInterval(() => { if (mode && !document.hidden) drawPicture(); }, 40);
const shot = () => { const c = grab(); if (!c) return null; const d = small.getImageData(0, 0, c.width, c.height); return { pixels: d.data.buffer, width: c.width, height: c.height }; };

async function watch(alive) {
  while (alive()) {
    const f = !document.hidden && eyeInfo && shot();
    if (f) {
      const r = await eye.ask('look', f, [f.pixels]);
      if (!alive()) return;
      if (r.digits && r.digits !== digits) { digits = r.digits; drawDots(); }
      if (r.state) show(r.state);
    }
    await wait(110);
  }
}

// ---- demonstrations
async function begin(next) {
  const me = ++run, alive = () => me === run;
  mode = next; eyeInfo = null; corners = []; digits = ''; game = null;
  drawDots();
  $('picture').style.touchAction = next === 'play' ? 'none' : 'auto';
  $('video').srcObject?.getTracks().forEach((k) => k.stop());
  $('video').srcObject = null;
  $('setup').hidden = next !== 'camera';
  document.querySelectorAll('[data-demo]').forEach((b) => { b.classList.toggle('on', b.dataset.demo === next); b.setAttribute('aria-pressed', b.dataset.demo === next); });
  $('source').textContent = t.source[next];
  const fen = next === 'premove' ? LADDER : START;
  // The looks are always learnt from the starting position.
  let s = await eye.ask('start', { fen: START });
  if (!alive()) return;
  if (next === 'camera') { show(s.state); return camera(alive); }
  small.canvas.height = $('picture').height = 480;
  $('picture').parentElement.style.aspectRatio = '';
  scene.set(START);
  const f = shot();
  const learnt = await eye.ask('learn', { ...f, corners: scene.corners }, [f.pixels]);
  if (!alive()) return;
  eyeInfo = learnt.eye;
  if (fen !== START) { s = await eye.ask('start', { fen }); scene.set(fen); if (!alive()) return; }
  show(s.state);
  watch(alive);
  if (next === 'opera') await replay(alive);
  if (next === 'premove') await ladder(alive);
  if (next === 'play') await answer(alive);
}
const settled = async (alive, fen) => { while (alive() && game.fen !== fen) await wait(60); };

async function replay(alive) {
  let fen = START;
  await wait(1200);
  for (const uci of OPERA) {
    if (!alive()) return;
    fen = await move(uci, fen, alive);
    await settled(alive, fen);
    await wait(650);
  }
}
async function move(uci, fen, alive) {
  const next = (await eye.ask('play', { fen, uci })).fen;
  if (alive()) await scene.play(uci, next, alive);
  return next;
}
async function ladder(alive) {
  while (alive() && !thought?.premoves) await wait(100);
  const list = thought?.premoves.map((m) => m.uci) ?? [];
  await wait(2500);
  for (const uci of list) {
    if (!alive()) return;
    await settled(alive, await move(uci, game.fen, alive));
    await wait(700);
    if (!alive() || over()) return;
    // Any defence will do: the list does not depend on it.
    await settled(alive, await move(game.legal[Math.floor(Math.random() * game.legal.length)], game.fen, alive));
    await wait(1100);
  }
}
async function answer(alive) {
  while (alive() && !over()) {
    if (!whiteToMove() && game.news !== 'lost' && thought?.fen === game.fen && thought.line.length) {
      await wait(700);
      if (alive() && !whiteToMove()) await settled(alive, await move(thought.line[0].uci, game.fen, alive));
    }
    await wait(100);
  }
}

// Dragging a counter, only in "play".
let held = null;
const where = (e) => { const c = $('picture'), r = c.getBoundingClientRect(); return [(e.clientX - r.left) * c.width / r.width, (e.clientY - r.top) * c.height / r.height]; };
$('picture').onpointerdown = (e) => {
  const [x, y] = where(e);
  if (mode === 'camera' && !eyeInfo && corners.length < 4) { corners.push([x, y]); setup(); return; }
  if (mode !== 'play' || scene.sliding) return;
  const s = scene.squareAt(x, y);
  if (s >= 0 && scene.men[s]) {
    held = { from: s, look: scene.men[s] };
    scene.men[s] = 0;
    scene.sliding = { look: held.look, at: [s % 8 + .5, (s >> 3) + .5] };
    $('picture').setPointerCapture(e.pointerId);
  }
};
$('picture').onpointermove = (e) => {
  if (!held) return;
  const s = scene.squareAt(...where(e));
  if (s >= 0) { held.to = s; scene.sliding.at = [s % 8 + .5, (s >> 3) + .5]; }
};
$('picture').onpointerup = $('picture').onpointercancel = () => {
  if (!held) return;
  scene.men[held.to ?? held.from] = held.look;
  scene.sliding = held = null;
};

// ---- a real camera
async function camera(alive) {
  $('news').textContent = t.look;
  try {
    const stream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: 'environment', width: { ideal: 1280 } } });
    if (!alive()) return stream.getTracks().forEach((k) => k.stop());
    $('video').srcObject = stream;
    await $('video').play();
  } catch { if (alive()) $('news').textContent = t.nocam; return; }
  setup();
}
function setup(problem) {
  $('setup-text').textContent = problem ?? t.corners(corners.length);
  $('learn').disabled = corners.length < 4;
}
$('learn').onclick = async () => {
  const f = shot(), me = run;
  const r = await eye.ask('learn', { ...f, corners }, [f.pixels]);
  if (me !== run) return;
  if (r.error) return setup(t.trouble[r.error] ?? r.error[0].toUpperCase() + r.error.slice(1) + '.');
  eyeInfo = r.eye; corners = [];
  $('setup').hidden = true;
  tell();
  watch(() => me === run);
};
$('again').onclick = () => { corners = []; setup(); };

// ---- the rest
document.querySelectorAll('[data-demo]').forEach((b) => { b.onclick = () => begin(b.dataset.demo); });
document.querySelectorAll('[data-promo]').forEach((b) => { b.onclick = async () => show((await eye.ask('settle', { promo: +b.dataset.promo })).state); });
$('copy').onclick = async () => {
  const body = [...$('moves').children].map((m) => m.textContent.replace('…', '...').trim()).join(' ');
  const head = mode === 'premove' ? `[SetUp "1"]\n[FEN "${LADDER}"]\n\n` : '';
  await navigator.clipboard.writeText(`${head}${body} *`);
  $('copy').textContent = t.copied;
  setTimeout(() => { $('copy').textContent = t.copy; }, 1500);
};
function speak(to) {
  language = to; t = words[to];
  document.documentElement.lang = to;
  $('language').textContent = t.other;
  $('language').lang = to === 'en' ? 'es' : 'en';
  document.querySelectorAll('[data-t]').forEach((e) => { e.innerHTML = t[e.dataset.t] && typeof t[e.dataset.t] === 'string' ? t[e.dataset.t] : english[e.dataset.t]; });
  document.querySelector('nav .button').textContent = t.code;
  if (mode) $('source').textContent = t.source[mode];
  if (game) { tell(); advise(); }
  if (mode === 'camera' && !eyeInfo) setup();
}
$('language').onclick = () => speak(language === 'en' ? 'es' : 'en');
if (navigator.language.startsWith('es')) speak('es');
begin(new URLSearchParams(location.search).get('demo') ?? 'opera');
