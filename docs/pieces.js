// A small set of flat chess pieces, drawn for this project on a 40 by 40 grid.
const base = '<path d="M9 35h22v-3.2c0-1-.8-1.8-1.8-1.8H10.8C9.8 30 9 30.800 9 31.800z"/>';
const shapes = {
  p: '<circle cx="20" cy="13" r="5.500"/><path d="M14.500 19h11l-2 2.500c.6 4 2.300 6.500 4.500 8.500H12c2.200-2 3.900-4.500 4.500-8.500z"/>',
  n: '<path d="M12.500 30c0-7 6-9 6.500-13.500-2 2-4.500 2.500-6 4L9 22.500 6.500 18.500 11 10.500l1-5.500 4 3.500c9-1.500 14.500 5 14 14 0 3-.5 5-1 7.500z"/>',
  b: '<circle cx="20" cy="5.500" r="2.500"/><path d="M20 8c5 4 7.500 7.500 7.500 11 0 2.800-1.400 4.700-3.300 6l1.300 5h-11l1.300-5c-1.900-1.300-3.300-3.200-3.300-6 0-3.500 2.500-7 7.500-11z"/>',
  r: '<path d="M10 6h4.500v3h3.200V6h4.600v3h3.200V6H30v8.500l-3.500 2.500.8 13H12.700l.8-13L10 14.500z"/>',
  q: '<circle cx="7" cy="11" r="2.300"/><circle cx="15" cy="7.500" r="2.300"/><circle cx="25" cy="7.500" r="2.300"/><circle cx="33" cy="11" r="2.300"/><path d="M12.500 30 7.500 13l6.500 7 1.500-11L20 19l4.500-10L26 20l6.500-7-5 17z"/>',
  k: '<path d="M18.300 2.500h3.400v2.800h2.800v3.200h-2.800V12h-3.400V8.500h-2.800V5.300h2.800z"/><path d="M12 30 8 20.500C6.500 15 13 11 20 16c7-5 13.500-1 12 4.500L28 30z"/>',
};
export function piece(letter) {
  const white = letter === letter.toUpperCase();
  return `<svg viewBox="0 0 40 40" fill="${white ? '#fff' : '#17191c'}" stroke="${white ? '#17191c' : '#17191c'}" stroke-width="1.6" stroke-linejoin="round">${shapes[letter.toLowerCase()]}${base}</svg>`;
}
