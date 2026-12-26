# Natural hands

Status: Tomasz approved this on 2026-12-26, and it is built in PR 124. Pictures of before and after are in the shared project files, folder `hands`.

## What and why

Tomasz, 2026-12-26: "Make the hands look better and more natural. They look botched now, AI generated, fix them."

This is about your own two hands, which are in front of the camera all the time (`crates/wars_art/src/tools/hands.rs`). They look botched for these reasons:

- Each hand is a pile of about 20 balls and tubes. They stick into each other, so every joint shows a hard seam.
- There are three fingers. Only the pointer moves alone, the other two move as one block.
- Fingers have two parts instead of three, so a fist becomes a lump.
- Grips do not fit. Fingertips come through the plank, and empty hands float in like paddles.
- Beads, a plaster and freckles make a small area busy.

## Decided with Tomasz

"Natural hands, lightly cartoon", picked on 2026-12-26 from three descriptions: four slim fingers and a thumb, real proportions, smooth skin.

## Ways to build it

| Way | For | Against |
|---|---|---|
| **One smooth skin made in code, which bends at the joints (chosen)** | No seams, full control of each finger, no download, fits the rules of the project | The most work on the shape |
| Keep the balls and tubes, and hide the seams | Quick | Still sausages. The shape itself is the problem |
| Take a ready hand model from the internet | A good shape at once | The project has no model files by rule. It adds to the download, needs a licence, and its style is not ours |

## How it works

**Shape.** A coarse cage of flat faces gives the form of a hand: a wedge-shaped palm, four fingers of different length on a curved row of knuckles, webs between them, and a thumb with its thick base. The code smooths the cage twice. Knuckles, the pads of the palm and the creases inside the fingers are part of the skin. Nails lie in the fingertips and are only a little lighter than the skin.

**Bending.** Each finger has three joints and moves alone. The thumb has three. Skin near a joint follows both bones, so it bends and does not break. For this, a vertex can name a second joint and its share. All other models have a share of zero and look as before.

**Colour.** One skin tone, with a little red on knuckles and fingertips and soft shade between the fingers. The teal sleeve and the watch stay. Beads, plaster and freckles go.

**Grips.** All twelve are set again, so that fingers lie on the thing and never go through it: empty, rock, gnome, bowling ball, frying pan, phone, plank, hammer, machine, hose, leaf blower, vacuum cleaner. Fingers close one after another, from the little finger to the pointer. Empty hands hang low and relaxed, with the thumb on the inside.

**What stays.** Timing of throws and hammer blows, the place of the thing in the hand, and the rule that hands stay in the lower half of the picture. So the game plays as before.

## Limits

| What | At most |
|---|---|
| Triangles of both hands | 6,500, the limit of today |
| Draw calls | 1 more, because each hand is drawn by itself |
| Picture files | none |

No limit in `tests/web/budgets.json` changes.

## Not part of this

- Hands of neighbours and of your family. They are big and simple by design and stand farther away.
- Light and shadows (pull request 121) and surface textures. Other threads own them. Today's light makes skin nearly white, and 121 changes that, so the skin tone gets a last look when both are in.

It has failed, even if it works, when hands look like plastic or like a real photo in a cartoon world, when a seam or a finger inside a thing is visible, or when hands hide the target.

## Order of work

1. The shape, looked at from all sides, open and as a fist.
2. The bending, with a test that the skin has no holes and stays within the limit.
3. All grips, each looked at in the art viewer, at rest and in motion.
4. The real game: throw, repair, phone and carry. Then new pictures in `docs/art` and the rules in `ART_DIRECTION.md`.
5. Pictures before and after for Tomasz, before the merge.

## Left to the builder

The exact lengths, the number of faces of the cage, and the angles of each grip.
