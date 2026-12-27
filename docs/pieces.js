// The pieces are modelled in Blender by art/pieces.py. Loaded early so that no move flickers.
const file = (c) => `pieces/${c === c.toUpperCase() ? 'w' : 'b'}${c.toLowerCase()}.webp`;
for (const c of 'pnbrqkPNBRQK') new Image().src = file(c);
export const piece = (c) => `<img src="${file(c)}" alt="" draggable="false">`;
