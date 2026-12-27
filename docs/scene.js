// A make-believe camera: a wooden board with counters, seen at an angle, under a lamp.
// Its pictures go through exactly the same code as a real camera's.
const W = 640, H = 480;
const CORNERS = [[104, 452], [566, 444], [474, 62], [186, 66]]; // a1 h1 h8 a8

function mapping(c) {
  const [[x0, y0], [x1, y1], [x2, y2], [x3, y3]] = c;
  const dx1 = x1 - x2, dx2 = x3 - x2, sx = x0 - x1 + x2 - x3;
  const dy1 = y1 - y2, dy2 = y3 - y2, sy = y0 - y1 + y2 - y3;
  const den = dx1 * dy2 - dx2 * dy1;
  const g = (sx * dy2 - dx2 * sy) / den, h = (dx1 * sy - sx * dy1) / den;
  return (f, r) => {
    const u = f / 8, v = r / 8, w = g * u + h * v + 1;
    return [((x1 - x0 + g * x1) * u + (x3 - x0 + h * x3) * v + x0) / w, ((y1 - y0 + g * y1) * u + (y3 - y0 + h * y3) * v + y0) / w];
  };
}
const at = mapping(CORNERS);

export class Scene {
  corners = CORNERS;
  constructor() {
    this.canvas = Object.assign(document.createElement('canvas'), { width: W, height: H });
    this.ctx = this.canvas.getContext('2d', { willReadFrequently: true });
    this.men = Array(64).fill(0);
    this.sliding = null; // {look, from: [x, y], to: [x, y], t}
    // Grain that differs from frame to frame, as a sensor's does.
    this.grain = [0, 1, 2].map(() => {
      const c = Object.assign(document.createElement('canvas'), { width: W, height: H });
      const g = c.getContext('2d'), d = g.createImageData(W, H);
      for (let i = 0; i < d.data.length; i += 4) { d.data[i] = d.data[i + 1] = d.data[i + 2] = Math.random() * 255; d.data[i + 3] = 20; }
      g.putImageData(d, 0, 0);
      return c;
    });
    this.tick = 0;
  }
  set(fen) {
    this.men = looks(fen);
    this.sliding = null;
  }
  squareAt(x, y) {
    let best = -1, near = 32;
    for (let s = 0; s < 64; s++) {
      const [u, v] = at(s % 8 + .5, (s >> 3) + .5), d = Math.hypot(u - x, v - y);
      if (d < near) [best, near] = [s, d];
    }
    return best;
  }
  man(x, y, look, lift = 0) {
    const g = this.ctx, ring = (r, dy) => {
      g.beginPath();
      for (let i = 0; i < 40; i++) { const a = i / 20 * Math.PI, [u, v] = at(x + r * Math.cos(a), y + r * Math.sin(a)); g.lineTo(u, v - dy); }
      g.closePath();
    };
    const [side, top, edge] = look === 1 ? ['#b9a98d', '#efe3c9', '#cdbd9d'] : ['#15100e', '#372a25', '#1f1714'];
    ring(.4, -3); g.fillStyle = `rgba(30,12,0,${lift ? .18 : .34})`; g.fill();
    for (let i = 0; i <= 7; i++) { ring(.36, i + lift); g.fillStyle = side; g.fill(); }
    ring(.36, 7 + lift); g.fillStyle = top; g.fill(); g.strokeStyle = edge; g.lineWidth = 1.5; g.stroke();
    ring(.23, 7 + lift); g.stroke();
  }
  draw() {
    const g = this.ctx;
    const quad = (f, r, w, h) => { g.beginPath(); for (const [x, y] of [[f, r], [f + w, r], [f + w, r + h], [f, r + h]]) g.lineTo(...at(x, y)); g.closePath(); };
    g.fillStyle = '#d9cbbd'; g.fillRect(0, 0, W, H);
    g.save(); g.shadowColor = 'rgba(60,30,10,.5)'; g.shadowBlur = 24; g.shadowOffsetY = 10;
    quad(-.45, -.45, 8.9, 8.9); g.fillStyle = '#6b3f25'; g.fill(); g.restore();
    for (let s = 0; s < 64; s++) {
      quad(s % 8, s >> 3, 1.01, 1.01);
      g.fillStyle = (s % 8 + (s >> 3)) % 2 ? '#e3c299' : '#a56c41'; g.fill();
    }
    for (let s = 63; s >= 0; s--) if (this.men[s]) this.man(s % 8 + .5, (s >> 3) + .5, this.men[s]);
    const m = this.sliding;
    if (m) {
      this.man(...m.at, m.look, 9);
      const [x, y] = at(...m.at);
      g.lineCap = 'round'; g.lineJoin = 'round';
      for (const [colour, extra] of [['#b98663', 3], ['#dba985', 0]]) {
        g.strokeStyle = colour;
        for (const [dx, dy, w] of [[-9, -6, 15], [8, -9, 15]]) { g.lineWidth = w + extra; g.beginPath(); g.moveTo(x + dx, y + dy); g.lineTo(x + dx + 16, y + 44); g.lineTo(x + 40, y + 90); g.stroke(); }
        g.lineWidth = 50 + extra; g.beginPath(); g.moveTo(x + 34, y + 78); g.lineTo(x + 120, 540); g.stroke();
      }
    }
    const lamp = g.createRadialGradient(190, 90, 40, 260, 220, 520);
    lamp.addColorStop(0, 'rgba(255,240,214,.22)'); lamp.addColorStop(1, 'rgba(32,16,24,.42)');
    g.fillStyle = lamp; g.fillRect(0, 0, W, H);
    g.drawImage(this.grain[this.tick++ % 3], 0, 0);
    return this.canvas;
  }
  // Slides the counters that turn one position into the next, king before rook.
  async play(uci, nextFen, alive) {
    const sq = (t) => t.charCodeAt(0) - 97 + (t[1] - 1) * 8;
    const from = sq(uci), to = sq(uci.slice(2)), next = looks(nextFen);
    await this.slide(from, to, alive);
    const rookFrom = [0, 7, 56, 63].find((s) => this.men[s] && !next[s] && s !== to);
    if (Math.abs(from - to) === 2 && rookFrom !== undefined && alive()) await this.slide(rookFrom, (from + to) / 2, alive);
    if (alive()) this.men = next;
  }
  async slide(from, to, alive) {
    const look = this.men[from], a = [from % 8 + .5, (from >> 3) + .5], b = [to % 8 + .5, (to >> 3) + .5];
    this.men[from] = 0;
    const start = performance.now(), time = 420 + 70 * Math.hypot(a[0] - b[0], a[1] - b[1]);
    for (let t = 0; t < 1 && alive();) {
      t = Math.min(1, (performance.now() - start) / time);
      const e = t * t * (3 - 2 * t);
      this.sliding = { look, at: [a[0] + (b[0] - a[0]) * e, a[1] + (b[1] - a[1]) * e] };
      await new Promise((r) => setTimeout(r, 16));
    }
    if (alive()) { this.men[to] = look; this.sliding = null; }
  }
}

export function letters(fen) {
  const out = Array(64).fill('');
  fen.split(' ')[0].split('/').forEach((row, i) => {
    let f = 0;
    for (const c of row) { if (+c) f += +c; else out[(7 - i) * 8 + f++] = c; }
  });
  return out;
}
const looks = (fen) => letters(fen).map((c) => c === '' ? 0 : c === c.toUpperCase() ? 1 : 2);
