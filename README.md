<div align="center">

# pieceblind

**Chess for a camera that can't tell a queen from a pawn.**<br>
It sees 64 squares that are white, black or empty. It follows the whole game anyway.

[**Try it in your browser**](https://theparkoursim-wq.github.io/pieceblind/) · [How it works](#how-it-works) · [Use it](#use-it) · [En español](#en-español)

[![test](https://github.com/theparkoursim-wq/pieceblind/actions/workflows/test.yml/badge.svg)](https://github.com/theparkoursim-wq/pieceblind/actions/workflows/test.yml)
![Rust, no dependencies](https://img.shields.io/badge/Rust-no_dependencies-5d2a1a)
![WebAssembly 200 KB](https://img.shields.io/badge/WebAssembly-200_KB-17191c)
![MIT](https://img.shields.io/badge/license-MIT-fbe1d1)

<img src="docs/demo.webp" width="880" alt="A camera view of counters on a board, the white and black dots read from it, and the chess position worked out, with five numbered premoves that end in mate">

</div>

## Why

Most camera chess projects train a neural network to recognise pieces, and it breaks on a new set, a new angle or a dim room. pieceblind never looks at what a piece is. You can play with checkers, bottle caps or coins, as long as one side is lighter than the other.

- **No model and no training data.** It learns your board from one look at the starting position.
- **It recovers from missed moves.** It keeps every game that fits what it saw and drops each one when a later picture contradicts it.
- **It finds premove mates**: a fixed list of moves that gives mate *whatever the other side plays*.
- **It is a full engine**, for the browser and for any chess program that speaks UCI.
- **Pictures stay on your device.**

## How it works

```text
camera ──► 64 colours ──► every game that fits ──► best move, or a premove mate
 vision.rs                 tracker.rs                search.rs   premove.rs
```

**The colours name the move.** A move takes a colour off one square and puts it on another, and those two squares identify it. Castling is the only move that shifts two pieces of one colour. The one thing colours can't say is what a pawn became. A test checks this on more than 500,000 legal moves.

**Missed moves are filled in.** The tracker looks up to three moves ahead for explanations and ranks them by how much each move would throw away. If it gets stuck, it goes back over the last few pictures and weighs them again. Measured on 40 engine games:

| The camera sees | Pictures | Position right at first guess | Lost |
|---|--:|--:|--:|
| every move, 30 random games (promotions told) | all | all | 0 |
| every 2nd move | 1707 | 1707 | 0 |
| every 3rd move | 1128 | 1071 (95%) | 0 |

**Premove mates** come from a search over *sets* of positions. After each of our moves the set holds every position the opponent could have reached. A move is allowed only if it is legal in all of them, and the list is done when every one has ended in mate. The tests play each list against every defence, and compare the search with brute force. For example, `2k5/8/8/7R/8/8/3p2R1/1K6 w` is won by `Rxd2 Rh6 Rg2 Rg7 Rh8#` against anything.

**The eye** compares the middle of each square with that square's own corners, on a logarithmic scale, so shade cancels out. It keeps adapting as the light changes.

## Use it

**In the browser:** open the [page](https://theparkoursim-wq.github.io/pieceblind/), choose *Use my camera*, set up the starting position and tap the four corners of the board.

**In a chess program** (Cute Chess, Arena, En Croissant and others): build it and add `target/release/pieceblind` as a UCI engine.

```sh
git clone https://github.com/theparkoursim-wq/pieceblind
cd pieceblind && cargo build --release
```

**As a library:**

```rust
use pieceblind::{chess::Position, tracker::{Seen, Tracker}, Game, Look};

let start = Position::default();
let after = start.try_move(start.find_uci("g1f3").unwrap()).unwrap();
let colours: Vec<Look> = (0..64).map(|s| after.look(s)).collect(); // from your camera

let mut tracker = Tracker::new(start);
assert_eq!(tracker.observe(&colours), Seen::Moved(1));
assert_eq!(tracker.best().moves[0].uci(), "g1f3");
```

`Tracker` works for any type that implements the `Game` trait, so other board games can use it too.

**The chess set** on the page was modelled in Blender by [`art/pieces.py`](art/pieces.py). [`art/pieces.glb`](art/pieces.glb) holds all six pieces, free to use.

**Hunt for premove mates:** `cargo run --release --example hunt -- KRRkp 5 20`

## What to know first

- The reading of pictures has been tested on drawn scenes with tilt, noise, uneven and fading light, not yet on a collection of real photographs. Tell me how it does on your board.
- A high camera works best. From a low angle, tall pieces cover the squares behind them.
- The game must be followed from a known position. It can't read a position from a single photo, because colours alone don't say which piece is which.
- The engine's strength has not been rated. Its move generator matches the published [perft counts](https://www.chessprogramming.org/Perft_Results).
- It is for study, recording your games and playing the computer on a real board. Using an engine against someone who hasn't agreed to it is cheating.

## Related work

Matching occupied squares to legal moves is a known idea: [Nayan](https://intothevoid.github.io/posts/nayan-give-your-computer-vision-and-then-play-chess-with-it-2026-02-21.html) does it with a webcam. [LiveChess2FEN](https://github.com/davidmallasen/LiveChess2FEN) and [ChessCam](https://github.com/Pbatch/ChessCam) recognise the pieces themselves with neural networks. What pieceblind adds is keeping several games in doubt at once, going back over earlier pictures, and premove mates.

## En español

pieceblind sigue una partida de ajedrez con una cámara que solo distingue **blanco, negro o vacío**. No reconoce piezas: deduce cada jugada con las reglas, así que puedes jugar con damas, tapas o monedas. Si se pierde una jugada, guarda todas las partidas posibles y descarta las que no encajan. También busca **premoves que dan mate juegue lo que juegue el rival** y los numera 1, 2, 3… [Pruébalo aquí](https://theparkoursim-wq.github.io/pieceblind/): la página está en los dos idiomas.

## Licence

MIT
