// Runs the Rust module. The page starts this file twice: one copy watches, one thinks.
const ready = (async () => {
  const { instance } = await WebAssembly.instantiateStreaming(fetch('pieceblind.wasm'));
  return instance.exports;
})();
let x;
const write = (bytes) => { const p = x.reserve(bytes.length); new Uint8Array(x.memory.buffer, p, bytes.length).set(bytes); return bytes.length; };
const say = (s) => write(new TextEncoder().encode(s));
const read = () => new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.text(), x.text_len()));
const state = () => JSON.parse(read());

let still = '', times = 0, followed = '', lostSince = 0, asked = 0;
const jobs = {
  start({ fen }) {
    if (!x.new_game(say(fen))) return { error: read() };
    followed = still = ''; lostSince = 0;
    x.state();
    return { state: state() };
  },
  learn({ pixels, width, height, corners }) {
    write(new Uint8Array(pixels));
    x.frame_size(width, height);
    const ok = x.learn(...corners.flat());
    return ok ? { eye: state() } : { error: read() };
  },
  // A picture counts once the same colours were seen twice running and no hand is in the way.
  look({ pixels, width, height }) {
    write(new Uint8Array(pixels));
    x.frame_size(width, height);
    if (!x.look()) return {};
    const digits = read();
    times = digits === still ? times + 1 : 1;
    still = digits;
    const calm = times >= 2 && !digits.includes('3');
    if (!calm || (digits === followed && !lostSince)) return { digits };
    if (digits !== followed || lostSince === 0) {
      followed = digits;
      x.follow();
      const s = state();
      lostSince = s.news === 'lost' ? Date.now() : 0;
      return { digits, state: s };
    }
    if (Date.now() - lostSince > 2500 && lostSince > 0) {
      lostSince = -1; // Tried once for this picture.
      if (x.recover()) { lostSince = 0; return { digits, state: state() }; }
    }
    return { digits };
  },
  settle({ promo }) { x.settle(promo); x.state(); return { state: state() }; },
  play({ fen, uci }) { return { fen: x.play(say(`${fen}|${uci}`)) ? read() : null }; },
  async think({ fen, past, n }) {
    asked = n;
    let out;
    for (const nodes of [60e3, 900e3]) {
      if (!x.think(say(`${fen}|${past.join(' ')}`), nodes, 40)) return {};
      out = state();
      postMessage({ n, thought: { ...out, fen } });
      // Let a newer question in before going deeper.
      await new Promise((r) => setTimeout(r));
      if (asked !== n) return {};
    }
    const sure = Math.abs(out.score) > 400;
    if (sure) {
      const black = out.score < 0 ? 1 : 0;
      if (x.premoves(say(fen), black, 7, 250e3)) return { thought: { ...out, fen, premoves: state().moves, black } };
    }
    return { thought: { ...out, fen, done: true } };
  },
};
onmessage = async ({ data }) => {
  if (data.job === 'think') asked = data.n;
  x ??= await ready;
  postMessage({ id: data.id, n: data.n, ...(await jobs[data.job](data)) });
};
