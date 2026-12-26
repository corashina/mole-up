# A new layout for every screen

Status: waits for Tomasz's approval. Written on 26 December 2026.

Marks:
- **[T]** Tomasz decided or asked for it.
- **[C]** Claude chose it. Tomasz can change it.

## 1. What we want and why

Tomasz asked to fix the layout and structure of the interface, but not its theme or colours. Weapons stand in one row at the bottom middle, all next to each other. Labels such as "Hand" and "Calls" go. The signs for house damage get smaller **[T]**. Of five layouts Tomasz picked number 1, "Thin bars at the top" **[T]**.

**What is wrong today** (seen at 1920x1080 and 1366x768)
- In a fight the tools stand in four panels, and the number keys run across two of them.
- Before a fight each packed tool shows twice. On a laptop Grandpa is cut off.
- The shop hides 28 goods behind six tabs and leaves its lower part empty.
- The settings need four tabs for one screen of content.
- The explanation of a tool is at the right in the shop, but at the bottom in the arsenal.

**Goals**
- One place for each kind of information, the same on every screen.
- Nothing shows twice, and nothing shows that the player cannot use now.
- Everything fits at 1366x768 without scrolling.

**Not goals**
- New colours, a new theme, new fonts or new pictures of tools and houses.
- Touch or gamepad.
- New rules of the game. Those are in [the design of the tools](https://github.com/corashina/neighbor-wars/pull/120).

**It has failed if**
- You look for a tool in the row and find it slower than today.
- Two messages lie on top of each other at any window size.
- You no longer notice that your house is about to lose.

## 2. Approaches

![The five layouts](2026-12-26-screen-layout/five-layouts.jpg)

| Layout | Good | Bad |
|---|---|---|
| **1. Thin bars at the top (picked by Tomasz)** | Smallest damage bars. The game stays free on all sides | The numbers are small |
| 2. Houses in the corners | You see at once whose house it is | Family and house share a corner |
| 3. One strip along the bottom | Nothing at the top except attacks | The strip covers the garden in the whole width |
| 4. Large chosen tool, no panels | Lightest look | Hard to read on a bright sky |
| 5. Everything in one block | Your eyes stay in one place | The block is large and hides the ground in front of you |

## 3. The fight

![Fight, before a fight and shop](2026-12-26-screen-layout/fight-ready-shop.jpg)
![The other screens](2026-12-26-screen-layout/other-screens.jpg)

Sizes are in `em`, which is 20 px at 1920x1080.

| Place | What stands there | |
|---|---|---|
| Top middle | One small panel: your house, its bar and number, their number, bar and house. Bars are 7 em long and half an em high | [T] smaller, [C] sizes |
| Below it | Attacks. The first one has words and seconds, up to two more only a picture and seconds | [C] |
| Top left | One card: a hint for new players, or the arrow to a thing in the garden | [C] |
| Middle | Aim, power of a throw, direction of an attack, and one line for the E key | as today |
| Above the row | One line at a time, see below | [C] |
| Bottom middle | The row: rocks on Q, then up to ten tools on 1 to 0 | [T] |
| Bottom left | Grandpa (F) and Son (G) | [C] |
| Bottom right | What you carry for machines, planks and coins. Planks and coins always show, also at 0. Stones, potatoes and rockets show only when you carry some | [C] |

**House bars**
- The number says how much of the house is left before it loses. 0% means lost. Today the number says how much is down, while the bar shows what is left **[C]**.
- Under 25% the number turns yellow and the bar pulses once.
- Rooms that crack: a yellow crack sign with their number beside the house. "2 rooms cracking" goes.

**The row**
- All tools have the same ground, the same size and no group **[T]**. A machine, a mattress and a phone call stand there like a rock.
- Each tile has the key at the top left, a small sign for attack, defence or support at the top right, and at most one note at the bottom right.

| State | The tile shows |
|---|---|
| Chosen | Light frame and yellow ground |
| The arrow leads you to it | Light frame only, until you are there or 20 s have passed |
| Ready | Picture |
| Waits | A dark cover that sinks |
| Somebody is on the way | Yellow note with seconds |
| Call that costs coins | Price. Red if you cannot pay it |
| Machine with loads | 3/4. Red at 0/6 |
| Broken | Hammer |
| Switched off | "Off" |
| Right moment comes near | Yellow fills the tile from below and it flashes when a perfect click is possible. "Less flashing" removes the flash |

- The row is as long as the number of tools. A new player sees one tile with rocks.
- In free play the first ten have keys. A tool without a key joins the row at the end for as long as you hold it.

**A thing in the garden.** Its key shows the arrow and the light frame. The tool in your hand stays yellow and still works. E uses the thing when you are there **[C]**.

**The ring for the right moment [C].** It shows only while the tool is in your hand and the attack is in reach. A thin yellow ring appears about 1.5 s before the hit and closes around the aim. It meets the aim when a perfect click becomes possible. There it stays, thicker, for as long as a perfect click is possible, and then it goes. The tile fills in the same time. So the rules send two things: a value from 0 to 1 that reaches 1 when the perfect moment begins, and whether a perfect click is possible now.

The power of a throw stays an arc that fills, so the two cannot be mistaken for each other. Only one of them shows at a time.

**The line above the row** shows the first of these that applies:
1. How long you still lie on the ground.
2. Why something did not work.
3. What a phone call needs: missing coins, "Point at their side", or "Click to call".
4. The name of a tool, for two seconds after you choose it.

**Grandpa and Son** are two tiles. A yellow dot means "waits for you". Above them stands what they would do now, such as "Attack: catapult", only while one of them waits and you look at something they can act on. What each one does now is told in the tools window (section 4).

**What goes:** the panels Garden, Hand and Calls with their labels, the label "Right mouse: All tools", the names "Your house" and "Their house", the text card of the phone, and the name of a carried thing. You see the thing in your arms, and the line for the E key names it: "Put down the fridge".

**Sounds as text** (off unless switched on) stand above the panel at the bottom right.

## 4. The tools window during a fight

The right mouse button opens it and the fight waits, as today.

- The row stays where it is. A card right above it explains the tool under the mouse or the focus: picture, name, sign, what it does, how to use it, and its state in words.
- A click on a tile chooses the tool and closes the window. For a thing in the garden the arrow appears.
- Grandpa and Son stay visible at the left, and the card explains them and what they do now.
- A click on the planks at the bottom right shows the arrow to the pile, and the card explains them.
- In free play the tools without a key stand in a grid beside the card.
- Its name is "Tools". The word "arsenal" goes, also in the settings **[C]**.

## 5. Before a fight: "Get ready"

- **Top:** Back, title, coins, Shop.
- **Large card:** the house, who lives there, what they say, what they love, and the prize.
- **Right column, 20 em:** the chosen tool with picture, name, sign, text and one button: "Take along" or "Leave at home".
- **Still at home:** owned tools that stay. Without any, the card of the house takes the space.
- **Bottom row:** the ten places in the order of the keys, then Grandpa and Son, then "Start the fight".
- Free places are outlines. No tool shows twice.
- A click on a tile explains it. A second click on the same tile, Enter, or the button moves it.
- With ten tools packed, or five large machines, the button is grey and says "No place left" or "Five large machines at most".
- "Start the fight" has the focus when the screen opens, so Enter starts at once.
- **Free play** keeps its rules of today: every tool comes along, but only five large machines. The first ten tools have the keys. The others stand where "Still at home" is, under the title "Also with you". The large machines that stay at home are grey there, and only machines can be exchanged **[C]**.

## 6. Shop

- One grid with eight columns and all goods, without tabs **[T]** for the one collection, **[C]** for the grid.
- Order: yours, then for sale by price, then locked. The order changes only when you open the shop, so nothing jumps after you buy.
- Yours have dots for the level, for sale has the price, locked has a lock.
- The same right column of 20 em as before a fight, with one button: Buy, Improve, or the reason why not.
- Signs for attack, defence and support are explained once, at the top.
- Forty goods fit at 1366x768. With more, the grid scrolls and the right column stays.

## 7. The other screens

| Screen | Change |
|---|---|
| Pick a house | Same ten cards, larger pictures. The neighbour's name is the headline, as before a fight. A lock instead of the word "Locked" for each, and one line at the bottom of a card instead of badges |
| Settings | All on one page without tabs: sound, comfort and game at the left, all keys at the right |
| Result | Houses with the same small bars and numbers as in the fight, one line of coins (damage + win, and what you have), new goods with pictures |
| Title, pause, questions | Stay. They already have one main button and nothing twice |

The same button keeps the same place: Back at the top left, coins and Shop at the top right, the main button at the bottom right.

## 8. Small windows and large text

![640x360, and the largest text at 1366x768](2026-12-26-screen-layout/small-window-and-largest-text.jpg)

| Window | What changes in the fight |
|---|---|
| Narrower than 66 em | The two corners move above the row |
| Narrower than 44.5 em | Tiles shrink so that all eleven stay in one row. The sign for attack, defence or support goes |
| Lower than 26 em | Hints wait while the window is so low, except the arrow to a thing in the garden, which shows as an arrow alone. The line for E moves down above the row, and a line from section 3 replaces it for as long as it shows |

The window is never smaller than 40 x 22.5 em. Below 1280x720 the largest text sizes therefore grow only as far as this allows **[C]**.

Menus scroll inside their frame when they do not fit. The top row and the main button never scroll away.

## 9. Limits

- `tests/web/budgets.json` stays as it is. No blur and no new graphics pass.
- The page is touched only when something visible changed, as today.
- Rules stay in `wars_ui/src/*.rs` without browser code, drawing in `dom/`.
- Colours, corners and shadows come only from the variables in `ui.css`. The six colours of the old groups go. The ground of the row is today's `--hand`.
- Text has a contrast of at least 4.5 to 1. Signs differ in shape, not only in colour.
- Every screen works with arrow keys, Enter and Escape alone.

## 10. Steps

Each step is one pull request that Tomasz can play.

| Step | What is in it | Needs |
|---|---|---|
| 1 | Houses, settings, result, and in the fight the bars, attacks, corners and the line above the row | Nothing |
| 2 | The one row and the tools window | The first small pull request of the tool family |
| 3 | Get ready and shop | The same |

- That small pull request brings the rules: rocks on Q and tools on 1 to 0, one order for all, the ten places for mattress and mirror too, the new version of the saves, and for each tool its sign and texts. This work draws them. Until step 2 the tools stay in their three panels, without labels.
- The filling tile and the closing ring come with step 2. They show nothing until a tool sends "how close is the right moment".
- Browser tests change with their labels and keys: `fixtures.js`, `arsenal.spec.js`, `shop.spec.js`, `free-play.spec.js`.
- **Done when** the preview moment `#crowded` shows no overlap at 640x360, 1280x720, 1366x768 and 1920x1080, each with the smallest and the largest text, and all browser tests pass.

## 11. Left to the builder

- Names of files, types and classes.
- Exact sizes, inside the pictures above.
- Short words for states, in the style of today's texts.
- Movement: a chosen tile may grow a little, and nothing else moves without a reason.
