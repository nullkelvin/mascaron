# The .masc file

One file holds a face and everything it needs to move. A player unpacks it, runs its small number programs and paints dots.

Version 1.0. All numbers are little-endian.

| Bytes | What |
|---|---|
| 0-3 | `MASC` |
| 4 | Major version. A player refuses a number it doesn't know |
| 5 | Minor version. A higher number only adds parts, which older players skip |
| 6-7 | Flags, 0 |
| 8-11 | Size of the content once unpacked. Players refuse more than 64,000,000 |
| 12- | The content, packed with raw DEFLATE |

The content is a row of parts. Each has a name of 4 letters, a length (4 bytes) and that many bytes.

| Part | What | Unit |
|---|---|---|
| `META` | JSON: name, count, groups, contours, tongue, eyes, shapes, credits | |
| `DOTP` | Where each dot is: x right, y up, z to the viewer | 1/1000 |
| `DOTC` | Its colour: red, green, blue | 1/255 |
| `DOTN` | The direction its skin faces | 1/100 |
| `DOTS` | Its size | 1/100 |
| `BIND` | The triangle it sits on, and its share of the 2nd and 3rd corner | 1, 1/100 |
| `MESH` | The control points | 1/1000 |
| `TRIS` | Three control points per triangle | |
| `SHPN` | For each shape, how many points it moves | |
| `SHPS` | For each of those: point, x, y, z at full strength | 1, 1/1000 |
| `MOVE` | JSON: all movement | |

**Number parts** start with how many rows there are (4 bytes) and how many columns (1 byte). Then comes one column after another: 1 byte that says 0 for plain numbers or 1 for steps from one number to the next, all low bytes, all high bytes. The numbers are 16 bits wide and have a sign; steps wrap around.

**Groups** say which dots belong together, as first dot and how many: `skin`, `eyeR`, `eyeL`, `lidR`, `lidL`, `mouth`. Left and right are the person's own. In an eye, the first `shadow` dots are the shade of the lid and the last `under` dots are the clean eyeball that shows when the eye turns.

**The mouth** hides its teeth and tongue outside of its contour. There are two tongues: one for talking, and one that hangs out. `tongue` says which triangles are the second one: the first and how many. Its dots show only while the shape `tongueShow` is above 0.01, as strongly as that shape, up to 1: inside the contour, and wherever they are further in front than the contour's lowest point. Meanwhile its triangles hide the skin behind them, wherever they are that far in front, up to a quarter of a triangle beyond their edge. Faces from before version 0.2 have neither `tongue` nor `tongueShow`.

## Movement

`MOVE` holds:

| Key | What |
|---|---|
| `expressions`, `moves` | Expressions and dot animations, as small programs |
| `habits` | Small natural movements |
| `visemes` | The 22 mouth shapes |
| `ipa`, `names` | From a phonetic letter, or a name such as "PP", to a mouth shape |
| `reading` | How English is read: `en`, with the content of a [.lang file](lang-format.md). Other languages come as files of their own |
| `tour`, `text` | What `demo()` shows and says |
| `shapes`, `mouth`, `use` | Names of the shapes, which of them belong to the mouth, and the places of those that players use directly |

Expressions and dot animations are small programs:

1. Start a list with the inputs, then add `constants`.
2. Go through `once` in threes: operation, a, b. Add the result to the list.
3. For dot animations, go through `each` in fours: operation, slot to fill, slot a, slot b. A slot is a list with one number per dot. Operation 14 fills a slot with number a of the first list.
4. `out` says where the results are. -1 means that nothing changes.

| Number | Operation | Number | Operation |
|---|---|---|---|
| 0-3 | a + b, a - b, a × b, a / b | 9-11 | sin a, cos a, e^a |
| 4, 5 | smaller, larger of a and b | 12 | a^b, with a at least 0 |
| 6-8 | size of a without sign, a rounded down, root of a | 13 | 1 if a < b, otherwise 0 |

An expression's input is the seconds since it began. Its `out` lists the strength of each entry in `shapes`, then the head's turn, nod and tilt, then where the eyes look.

A dot animation's inputs are its progress (0 on the face, 1 gone), the seconds since it began, and half the width and height of the view. Slots 0 to 12 start as position, direction, resting x and y, three random numbers, and the place on a flat square. Its `out` lists position (3), direction (3), fade, glow, grow, loose, dye, even and tint (3). With `view`, position and direction are turned with the head first.

## The same face everywhere

Blinks and small movements use one random generator: `seed = seed × 48271 mod 2147483647`, and the result is `seed / 2147483647`. The same seed gives the same face at the same moment in every language.

`spec/tests/moments.json` holds a 56-second script and what must come out of it; `pictures.json` does the same for all animations. `players/check.sh` runs every player against both.

`tools/behaviour/all.sh` rebuilds the movement data from the web player, then the sample face and these tests.
