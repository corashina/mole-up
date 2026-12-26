# One family of tools, with more defence and support

Status: approved by Tomasz on 26 December 2026. All four steps of section 9 are built.

Marks, as in [docs/plan.md](../../plan.md):
- **[T]** Tomasz decided or agreed to it.
- **[C]** Claude chose it. Tomasz can change it.

All numbers are start values for the first play test. The builder may tune them, unless they are marked [T].

## 1. What we want and why

Tomasz asked: do not split the tools into hand, phone and animals. "They should all be same type but do different things." Add more defence and support tools that are new, creative, fitting, fun, interactive and effective **[T]**.

Today 24 of the 26 tools attack or disturb. Only the mattress and the mirror are sold as defence, and coins come only from damage. So attacking is nearly always the better choice, and defending is dull.

**Goals**
- One collection of tools. What a tool does matters, not how somebody holds it.
- Defence is a game of its own: you see an attack coming, choose an answer and time it.
- A good block feels as good as a good hit, and gives something back.
- Support tools change how you fight. They do not only add numbers.

**Not goals**
- No new attack tools. The weather weapons are the work of another thread.
- No new graphics settings, no second camera, no touch or gamepad.

**It has failed if**
- A player can sit behind defence, and the fight never ends.
- Two tools feel the same.
- You need to read a text to know when to click.
- The neighbour blocks so well that attacking feels useless.

## 2. One collection

| Rule | |
|---|---|
| The shop and the arsenal show one collection, without groups for hand, machines, phone and animals | [T] |
| Each tool has one small sign: attack, defence or support. The family has its own place | [T] |
| Garden space and the coins for a call are a note on the tool | [T] |
| Defence and support tools use the ten places too, also the mattress and the mirror. Rocks, planks and the family stay free | [T] |
| At most five of the ten are large machines | [T] |
| In a fight all ten stand in one row. Keys 1 to 0 choose them, and Q takes rocks | [T] |
| The key of something that stands in the garden shows an arrow to it. E uses it there | [T] |

**Which sign today's tools get [T]**
- Defence: leaf blower, mattress, mirror.
- Support: pizza, bees, tennis ball machine, dog.
- Attack: everything else.

**Details [C]**
- "Large machine" means what `Item::way()` calls `Way::Machine` today. No new tool is one.
- The order in the collection is the order in which tools unlock. The order in the row is the order in the collection.
- An old save keeps every tool. If a player had ten tools and also a shield, the shield stays at home until they make room. The save gets a new version.
- Free play brings more than ten tools. The first ten get the keys, and the arsenal has the rest, as today.
- Q can be changed in the settings, like every key. A player who has put something else on Q keeps that, and rocks get the next free spare key.

## 3. The shared rule for attacks

### Approaches

| Approach | Good | Bad |
|---|---|---|
| Each tool on its own, as today | Fastest start | Every defence tool needs its own list of attacks. New attacks slip through |
| **One shared rule (chosen by Claude, told to Tomasz)** | New attacks and new defences fit together by themselves. Timing feels the same everywhere | More work before the first tool |
| Only real physics | Funny surprises | A perfect click can still miss, so good timing would not pay |

### The rule

Every attack that can be stopped says four things: who sent it, how it comes, when and where it hits, and how large it is.

| How it comes | Attacks |
|---|---|
| **From above** | Everything that comes down steeper than 45 degrees when it hits: piano and bathtub, stones and furniture from the catapult, hail, little gnomes, and pots, rocks or gnomes thrown in a high arc |
| **Flying** (light, under 5 kg, or an animal in the air) | Rocks, gnomes, little gnomes, potatoes, frying pan, rockets, tennis balls, bees |
| **Along the ground** | Lawnmower, washing machine, bowling ball once it rolls, dog, goats, the remote-controlled car |
| **None of these** | Laser (mirror), wrecking ball (four rocks), water truck and moles (support under the room), storm (leaf blower), magnet, vacuum cleaner's furniture (mattress), pizza |

- What can come along the ground or fly is fixed for each kind. "From above" depends on the path of this one throw. So an attack can come in two ways: a rock in a high arc comes from above and also flies.
- Damage of the "none" row stays as it is. Their answers today stay their answers.
- A new kind of attack has to say whether it is light and whether it runs along the ground. Without that the program does not build. The weather thread says it for its weapons.

**Timing [T for the idea, C for the numbers]**

| Your click | What happens |
|---|---|
| Perfect: 0.10 to 0.50 s before the hit | The attack is stopped fully, and the tool does its best trick |
| Nearly: up to 1.0 s before, or in the last 0.10 s | The attack lands in your garden instead of in the house |
| Neither | Nothing is stopped |

The clock counts until the hit. The net and the rug have clocks of their own, see sections 4.2 and 4.3.

- After a perfect or near click the tool rests for its full time. After a miss it rests for 3 s, so that clicking all the time does not help.
- The sign for the right moment: the tool's place in the row fills up and flashes when a perfect click is possible, and the crosshair closes like a ring at the same time. A rising sound says the same for the ear. "Less flashing" shows the ring without the flash.
- The sign shows only while you have that tool in the hand and the attack is in reach. It never tells you to change the tool.

**What a block pays [T for the idea, C for the numbers]**

| Size of the attack | Near | Perfect |
|---|---|---|
| Small: a rock, potato, little gnome, tennis ball | 1 coin | 2 coins |
| Medium: a stone, gnome, pot, rocket, ball, pan, animal, mower, washing machine, car | 5 | 10 |
| Large: piano, bathtub | 12 | 25 |

- All blocks together pay at most 150 coins in a fight. Damage pays about 490 coins in a won fight.
- Quiet defence (mattress, mirror, cardboard house) pays like a near block. So do the leaf blower and a firework that hits a plane.
- An attack that goes back counts as yours from then on. Its damage pays you like any other.
- The other side can block it again. Each trampoline or net rests after a block, so this ends by itself.
- An attack pays once for each side.

## 4. The four new defence tools

Three need timing, and one is quiet **[T]**. The tools themselves are **[T]**, their details **[C]**.

### 4.1 Trampoline: from above
- **Use.** You hold it in both arms. Go close to the shadow, and click just before the hit. The trampoline shoots up on long springs, meets the thing above the roof and comes down again.
- **Reach.** The shadow is at most 4.5 m away from you, measured on the ground. So the front garden covers the front half of the house, and you must run for the back half.
- **Why the springs.** Most heavy things fall on the roof, where a trampoline on the lawn would never meet them.
- **Perfect.** The thing flies back and lands on the sender's house, at the same place mirrored across the fence. If nothing stands there any more, it takes the nearest part that does.
- **Near.** It falls in your garden, 3 to 5 m away from the house and not on you.
- **Rest.** 45 s after a large thing, 20 s after anything else.
- **How the other side beats it.** Send something flat, or two things at once.

### 4.2 Butterfly net: small flying things
- **Use.** Click to swing. It reaches 3.5 m in front of you.
- **When is perfect.** Here the clock counts until the thing comes into reach, not until it hits the house. So you swing at what will arrive in the next half second. A potato flies through the whole reach in an eighth of a second, and nobody could catch it otherwise.
- **Perfect.** Everything in reach is in the net, up to three things. Click again to throw them, one for each click, with the button held for more power. They do what they always do, for you. A caught gnome has its fuse out until you throw it.
- **Bees.** They hover, so a swing at bees in reach is always perfect. Caught bees are one thing. Thrown, they chase the neighbour.
- **Near.** The things drop at your feet and do nothing.
- **Rest.** 6 s. The net does not catch while it is full. Changing the tool keeps what is in it.
- **How the other side beats it.** Heavy things, and many things at once.
- **Different from the leaf blower:** the blower sends things back at once, wherever they came from, for as long as its battery lasts. The net keeps them, and you choose where they go.

### 4.3 Rug: along the ground
- **Use.** Click to roll it out in front of you, 2 x 3 m, on your own lawn. You keep the cord in your hand while the rug is your chosen tool. Click again when something is on it.
- **When is perfect.** Here the clock counts until the thing leaves the rug, not until it hits the house.
- **Perfect.** It tumbles back over the fence. The lawnmower and the washing machine then work against their owner. The bowling ball flies back and rolls on. Dog and goats run home, and what the dog carried stays with you.
- **Near.** It falls over and stops there. A machine goes home and starts its wait again.
- **After a pull** the rug is rolled up in your arms and rests for 15 s. E picks up a rug that lies on the lawn.
- **Computer neighbour.** A ball is over the lawn in less than a second. So the pensioner runs with the rug when somebody only swings the ball, and you can fool them.
- **How the other side beats it.** Everything that flies.

### 4.4 Cardboard house: quiet
- **Use.** Click to put up a painted front of your house, 3 m wide and 2.5 m high, on your own lawn. It must stand at least 3 m away from the house. E takes it down again.
- **What it does.** One in three shots of the other side's machines, and one in three new targets of the neighbour, go for the cardboard. It stops what hits it.
- **It holds six points.** A light thing takes one, a stone three, and anything larger breaks it. The laser burns it down in one go.
- **After that** it is gone for 90 s.
- **On the other side.** The neighbour's cardboard house fools your machines, Grandpa and Son in the same way. You aim yourself, so it never fools you. You can knock it down first.
- **Calls and animals** are not fooled, except those of the computer neighbour, because they choose the target.

## 5. The four new support tools

Three help your side, and one disturbs the neighbour **[T]**. The tools themselves are **[T]**, their details **[C]**.

### 5.1 Paint balloon
- **Use.** Throw it like a rock. It does no damage.
- **On their house.** Grandpa and Son attack the splash for 20 s **[T]**, unless they are repairing or holding up a room. The next shot of each of your machines goes there too, even if it comes later than that.
- **Why the next shot.** Tomasz agreed to 20 s for the machines as well. But a catapult waits 75 s between two shots and a laser 100 s, so most machines would never shoot at the paint. This is a change by Claude.
- **The paint is over** when every machine has shot at it and the 20 s have passed, when nothing stands there any more, or after 100 s.
- **Computer neighbour.** Its own next throws go for its splash too, for 20 s.
- **On the neighbour.** They wipe their eyes for 2 s and cannot use their hands. The machines do not follow.
- **Rest.** 45 s.
- **How the other side beats it.** The garden hose washes it off, and a mattress in front of the splash takes the shots.
- **On your screen**, when it hits you: colour at the edges for 2 s. You still see the middle.

### 5.2 Barbecue
- **Use.** Click to put it on your lawn. Press E at the grill to put a sausage on, and E again to take it off.
- **Golden: 6 to 8 s after the start.** For 20 s you walk 30% faster and need 40% less time to load, repair and hold up rooms. Grandpa and Son get the same, and rest 40% less.
- **Too early:** nothing, and the sausage goes back on.
- **As built:** loading a machine takes no time in the game, so only walking, repairs and supports get quicker. A knocked over grill stands up again at once, and the next sausage can go on 15 s after one fell into the grass. The neighbour does something else while the sausage cooks, and comes back in time or forgets it.
- **Burnt, after 8 s:** thick smoke around the grill for 10 s. The neighbour cannot aim at you while you stand in it.
- **The grill shows** pale, golden or black sausages, and it hisses louder near the end.
- **Rest.** 45 s after a golden or burnt sausage.
- **How the other side beats it.** A rock knocks the grill over. You stand it up again with E, as you repair a machine.
- It does not speed up machines. They would need new limits for damage.

### 5.3 Remote-controlled car
- **Use.** Click to drive, and click again to stop. While you drive, the walking keys steer the car, seen from the driver's seat, and you stand still. You can look around freely. There is no second camera.
- **To be seen from 20 m** the car is a toy jeep, 0.9 m long, with a tall flag. While you drive, an arrow at the edge of the screen shows it when you look away.
- **Way.** It passes under the fence, drives 5 m/s and stays in the two front gardens.
- **What it brings.** It picks up what it touches: up to three of their stones, potatoes, rockets or planks from their pile. Back on your lawn it puts them down, and they are yours.
- **What you have no use for** turns into 10 coins for each thing on your lawn. These coins do not count for the limit of 150.
- **Rest.** 30 s after it came home, 45 s after it was lost.
- **As built:** their pile of planks counts as one thing. If your hands are full of planks already, it is worth 10 coins like everything else that you cannot use.
- **How the other side beats it.** A rock beside it, a rug, or the lawnmower. What it carried stays there. If you fall over, the car stops until you stand again.

### 5.4 Party speaker
- **Use.** You carry it on your shoulder. A click starts eight seconds of music. Then click on every beat, 100 beats a minute.
- **While you keep the beat** the neighbour dances. They can walk slowly but have no hand free. You have no hand free either. Machines, family and animals of both sides go on.
- **A click counts** within 0.15 s of the beat. Two missed beats in a row end the music.
- **To see and hear.** A ring closes around the crosshair on each beat, and the drum plays on it. The ring follows the fixed step of the game, not the sound card.
- **Reach.** 14 m, and a house that still stands between you two stops the music. So whoever goes indoors or behind the house is safe.
- **Rest.** 60 s.
- **How the other side beats it.** Dance away behind the house, which takes a few seconds, or be saved by a machine that knocks the one with the speaker over. A fall ends the music. The computer neighbour runs behind its house, because it never goes indoors.
- **As built:** the first two beats are only there to listen. A click between two beats costs the beat that comes next.
- **Different from bees and tennis balls:** these work alone. The speaker works only while you play it, but nothing stops the family beside you.

## 6. Who has them, and when you get them

The first defence and support tools come early, the rest one at a time. Each one first appears with a neighbour who uses it **[T]**. The table is **[C]**.

| Neighbour | New tools they bring | For sale after win | Price |
|---|---|---|---|
| 1 Homeowner | Trampoline, paint balloon | 1 | 140 and 120 |
| 2 Camper | Butterfly net | 2 | 180 |
| 3 Pensioner | Rug | 3 | 220 |
| 4 Dog owner | Remote-controlled car | 4 | 280 |
| 5 Surfer | Barbecue | 5 | 250 |
| 6 Gardener | Cardboard house | 6 | 260 |
| 7 TV fan | Party speaker | 7 | 380 |
| 8 Farmer | Rug and barbecue again | | |
| 9 Millionaire | Trampoline and cardboard house again | | |
| 10 Pest controller | Butterfly net and party speaker again | | |

- Trampoline and paint balloon after the first win are **[T]**.
- Each tool has one improvement. It shortens the rest, and for the net it adds one place. It never makes a hit stronger, as for every tool.
- The first fight stays easy. The homeowner throws a paint balloon at your house now and then, and the gnomes come to the splash next, which shows what paint does. The trampoline sends back rocks that you throw in a high arc, by the usual rule, but this neighbour is rarely perfect.
- Prizes go up so that ten wins still pay for 64 to 74% of the whole shop, as measured today. As built, the ten prizes grew from 10,070 to 13,800 coins, because the shop grew too.

**Grandpa and Son** use none of the eight new tools, so defence never plays itself. If you call them while you hold one, they throw rocks, as they do today while a tool is not ready.

**How the computer neighbour uses them**
- It plays by the same rules and the same timing **[T]**.
- Each neighbour has a skill for timing: how often a block is perfect, near or missed. From 10% perfect for the homeowner to 45% for the pest controller. It sees attacks only as well as today (`alertness`, `reaction`).
- The dance is a skill too. It misses beats.
- A neighbour does one thing at a time. Whoever blocks does not attack.

## 7. Balance

- Fights stay at about 4 to 8 minutes **[T]**.
- The scripted players learn to use defence and support, or the measured numbers would say nothing.
- All ten fights are measured again with the `duel` example, at least 16 fights each, with beginner and average players.
- If fights get too long, first make the rests of the defence longer. Then change the toughness of a house. Never make the timing window smaller, because that is the fun.
- **As measured after step 4**, in the middle of 16 fights each: 4.1 to 7.2 minutes for fights 2 to 10 with an average player, 4.6 to 7.8 with a beginner. The average player wins at least 10 of 16, the beginner at least 8. The first fight stays short on purpose (1.5 minutes with catapult and plane, 9 for a beginner with rocks only). What made fights longer is the toughness of the houses, not the timing. The tornado stays 12 s instead of 9 and the frying pan is heavier, or they would do too little there.
- A test proves that no kit of ten defence and support tools can hold out for ever: rocks still win against it, in the first house. Later houses never fall to rocks alone, so there the player has their usual tools: they won all 54 fights against ten such tools with perfect timing.

## 8. Limits

- `tests/web/budgets.json` stays as it is. The eight tools together may cost at most four more draw calls at the same time. Paint is a mark in the shader of the house or a flat piece on the wall, not a new pass.
- The rules live in `wars_tools`, without browser code, with a fixed step and seeded chance.
- Nobody gets hurt. People dance, sneeze, tumble and sit down.
- Few tests, as the README asks: one for the shared rule, one short test for each tool, one for old saves.

## 9. Steps

Each step is one pull request that Tomasz can play **[C]**.

| Step | What is in it | Done when |
|---|---|---|
| 1 | One collection, signs, keys, the shared rule, coins for blocks, trampoline, paint balloon, the homeowner uses both | You send a piano back, and your catapult hits your own paint |
| 2 | Butterfly net, rug, cardboard house, with camper, pensioner and gardener | Every way in which attacks come has an answer |
| 3 | Barbecue, car, party speaker, with surfer, dog owner and TV fan | All eight work for both sides |
| 4 | The last three neighbours, prizes, balance of all ten fights | The numbers in section 7 hold |

Models, sounds and hints for new players belong to the step of their tool.

**Work that other threads do**
- The interface thread builds the shop, the arsenal, the row and the closing ring in `wars_ui`. This work gives it, for each tool: the role, whether it is a large machine, the price of a call, the texts, and how close the right moment is.
- The order in step 1: first a small pull request with this data and the shared rule. Then the interface thread and the tools continue side by side on top of it. Step 1 is ready for Tomasz when both are joined, not before.
- The weather thread says for each of its weapons how it comes, as in section 3.
- The scene at the start of a battle and the shed go away. Nothing here needs them. Machines stand in the front garden from the start.

**What to try after step 1**
- Let a plane come and send the piano back. Did you know when to click?
- Throw paint at a corner, then watch your machines. Does it feel like giving orders?
- Do you ever choose to defend although you could attack?

## 10. Left to the builder

- Names and files inside each crate, and how the shared rule is written in code.
- All numbers after play tests, inside the rules marked [T].
- The look of each tool, inside the art direction. The look of the row belongs to the interface thread.
- How the computer neighbour decides between blocking, repairing and attacking.
