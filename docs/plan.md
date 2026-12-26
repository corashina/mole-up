# Neighbor Wars: game design and development plan

Status: Tomasz agreed to the main decisions on 23 December 2026. The details marked [C] wait for a look by Tomasz.

This plan replaces the plan for "Mole Up", where the player was a mole. That game and its plan stay in the Git history at commit `91a4e18`. The game was called "Fence Feud" until 24 December 2026, when Tomasz renamed it.

Marks used here:
- **[T]** Tomasz decided or agreed to it.
- **[C]** Claude chose it. Tomasz can change it.

All numbers are start values for the first play test, unless they are marked [T].

## 1. The game

You and your neighbour can't stand each other. Destroy their house before they destroy yours, with tools that you find at home.

| Topic | Decision | |
|---|---|---|
| Name | Neighbor Wars | [T] |
| Goal of the project | The game is fun. Everything else comes second | [T] |
| Platform | Web browser on a PC, mouse and keyboard | [T] |
| Language | Rust for the whole game | [T] |
| Camera | First person, 3D | [T] |
| Other neighbour | The computer. Online play may come later | [T] |
| Pace | Both fight at the same time. No turns | [T] |
| Win | 70% of their house is destroyed | [T] |
| Lose | 70% of your house is destroyed | [T] |
| Time limit | None. A fight takes about 4 minutes at the start and 8 at the end | [T] |
| Where you walk | Your house and your garden. A small fence keeps you out of the neighbour's side | [T] |
| A hit on a person | Knocks them over for a few seconds. Nobody gets hurt | [T] |
| Houses | Ten looks, all about 10 x 8 m with two floors and stairs | [T] |
| Neighbours | Ten, from easy to hard, one for each house | [T] |
| Style | Harmless cartoon, more detailed than today | [T] |
| Graphics settings | None that cost much. One look for everybody | [T] |

**What would make it fail**
- Both houses stand far apart and nothing seems to happen.
- Aiming is a chore, or hits look weak.
- A house still falls all at once.
- The neighbour feels unfair, because you did not see an attack coming.
- The game stutters when a house falls.

**Not in this plan:** online play **[T]**; phones, gamepads, accounts and a server **[C]**.

## 2. One fight, start to finish

1. **Look.** You stand in your garden. You see both houses and the neighbour behind the fence.
2. **Set up.** You place machines in your garden. The neighbour does the same.
3. **Attack.** You throw, aim and phone. Damage earns coins at once.
4. **Defend.** You hear a warning, step aside, repair the house or place a shield.
5. **Break.** Rooms crack, creak and fall one after the other.
6. **End.** The house that loses 70% first has lost. You watch the last fall, then you get your coins.

Rules that follow from this **[C]**
- The neighbour does not attack in the first 10 seconds.
- "Destroyed" counts fallen parts by weight, for each house separately. Repairs don't lower the number.
- If both houses pass 70% in the same fall, you win.
- After a knock-down of 3 seconds, a person can't be knocked over again for 3 seconds.
- If a room falls while you are in it, the rubble pushes you out and knocks you over.

## 3. The place

| Item | Size | |
|---|---|---|
| Houses | 10 x 8 m, two floors, stairs, inner doors | [T] size, floors and stairs |
| Between the houses | 16 m: your garden, the fence, their garden | [C] |
| Fence | 1.2 m high and see-through. Throws and animals cross it. People don't | [T] fence, [C] height |
| Reach of a full throw | About 23 m, so a rock reaches the far side of their house | [C] |

The two houses stand side by side. You also have a garden in front of and behind your house, so you can attack from different angles.

## 4. How a house breaks

- A rock makes a hole where it hits **[T]**.
- A room falls only when its own support is gone. The other rooms stay up **[T]**.
- Furniture falls separately when its floor goes **[T]**. Lamps and pictures fall when their ceiling or wall goes. They don't break easily **[T]**, but hard hits destroy them for good, and then nobody can use them **[T]**. A fridge stands one catapult stone and not two **[C]**.
- A fallen piece of a wall, floor or roof crumbles into low rubble once it lies still. Things fly over the rubble, so the front of a house does not shield the back **[T]**.
- Before a room falls, it cracks and creaks for at least 1.5 seconds **[C]**.

**Why it falls all at once today.** The game looks at everything that is still joined together. When the ground carries too little of it, or its balance is lost, all of it becomes one falling piece. This includes the side that still has good ground. Hits from outside already break a house in small parts.

**The change [C]**
- Each piece of a house knows its room. A room is one section: its walls, its floor and the roof or ceiling above it.
- The game asks for each room: does it still have support of its own, or through a neighbour room that can carry it?
- Only a room without support lets go. It breaks its joints to the rooms beside it and falls. The game then looks at the rooms above and beside it again.
- Large furniture is one simple body for each object. It stands still and costs nothing until its floor moves. Small things stay decoration.

**Tests that must pass**
- No single rock destroys more than 5% of a house.
- With the supports of one corner room gone, at least half of the house still stands.
- With all supports gone, the whole house still falls.
- The same hits give the same result in the same build.

## 5. Tools

You take ten tools into a fight **[T]**, at most five of them machines, because the garden has room for five **[C]**. Rocks are always there and don't use a place **[T]**. All tools are of one kind: each has only a small sign for attack, defence or support **[T]**. In a fight they have the keys 1 to 0 in one order, and rocks have Q **[T]**. You choose them on the screen "Get ready": what comes along stands in one row at the bottom, in the order of the keys, and one tool stands close up beside the neighbour **[T]**. The right mouse button explains the same row during a fight, and the fight waits **[C]**.
Machines stand in your garden. The neighbour can break them, and you can repair them **[T]**.

**The more advanced and expensive a tool is, the more it does by itself [T].**

| Group | Tools | What you do |
|---|---|---|
| You aim | Everything in the hand, and the giant slingshot | Aim and shoot **[T]** |
| You load, it fires | Catapult (stones **[T]**), potato cannon (potatoes), fireworks (rockets) | Walk over the things that lie in your garden to pick them up **[T]**. You carry four at most. Press a key at the machine to put them in **[C]** |
| You feed it from your house | Catapult, giant slingshot, potato cannon | Take a fridge or anything else from your own house in both arms and put it in **[T]** |
| It does everything | Tennis ball machine, lawnmower, washing machine, laser, magnet | Press a key once to switch it on **[C]** |

- Everything that stands or hangs in your house can be ammunition **[T]**. Each thing has its own size and weight **[T]**. A heavy one makes a larger hole, and you walk slower with it **[C]**. You carry one at a time, and can also throw it a few metres **[C]**. The catapult takes everything, the slingshot up to 110 kg, and the cannon small things up to 30 kg **[C]**. Things fly before stones do **[C]**.
- Machines that work by themselves fire over time at random places of the other house **[T]**. The cannon goes for a machine now and then **[C]**.
- A dearer machine breaks more in a minute **[T]**. Measured on all ten houses, a usual minute with one machine costs a whole house about 1.5% with the catapult, 2.5% with the fireworks or the washing machine, 3% with the lawnmower and 8% with the laser. The cannon also shoots at machines and people, and breaks 1%. A damaged house loses more. The tennis ball machine and the magnet break little and disturb the neighbour instead **[C]**.
- Houses get tougher from fight to fight, because the tools get stronger **[C]**. The first one is a wreck that rocks can bring down. Later a rock only cracks a wall. Measured with scripted players, in the middle of 16 fights each: the first fight takes 1.5 minutes with the first tools, and the others 4.1 to 7.2 minutes. Beginners need 4.6 to 7.8. With the family it is a little less.

### 5.1 The first six

| Tool | How you use it | What it does | How to stop it |
|---|---|---|---|
| Rocks | In the hand. Hold the button to throw farther | A small hole. Knocks a person over. No limit | Step aside, or a mattress |
| Catapult | Machine. You put stones in, up to 4. 75 s between shots | A heavy stone over the fence and over shields. Breaks a large hole in a roof or wall, and the shock throws people over | Break the machine |
| Potato cannon | Machine. You put potatoes in, up to 5 loads. 3 quick shots for each load, then 50 s to fill | Flies fast and straight. Good against machines, windows and people. Leaves a stinking gas **[T]**: whoever is in it coughs and has no hand free | Mattress |
| Laser | Machine. You switch it on. Burns for 4 s, then cools for 100 s | Cuts a line, and the embers go on eating the wall. Good for cutting off a wall or a support | A mirror sends it back |
| Plane by phone | Phone. Costs coins. Comes after 10 s | Drops a piano or a bathtub on the place you marked. The largest hit | Watch the shadow and leave. A firework can hit the plane |
| Moles | Let them go at the fence. 20 s to arrive | Dig away the ground under one corner. Molehills show their way | A rock or a hose next to the molehill sends them home |

### 5.2 Later

| Group | Tool | What makes it different |
|---|---|---|
| By hand | Garden gnomes | Burst in mid-air into eight little gnomes with lit fuses, and each of them explodes **[T]** |
| | Bowling ball | Rolls through doors and knocks out supports. Then it explodes inside the house |
| | Boomerang frying pan | Rings like a gong, which cracks the wall and breaks glass. Comes back. Catch it, or it hits you |
| Garden | Giant slingshot | Shoots any object that you pick up. Its own flower pots burst into pollen, which makes people sneeze and fall over |
| | Fireworks | Many coloured stars. The only thing that stops a plane |
| | Runaway lawnmower | Drives through the garden and into walls and machines. In the end its engine blows up |
| | Hose | Pickle juice, an acid **[T]**: eats holes, and makes walls soft for a time, so the next hit breaks more |
| | Leaf blower | Sends light things back over the fence |
| From the house | Vacuum cleaner | Sucks in your own furniture and shoots it, with a bag of dust that bursts there |
| | Jumping washing machine | Hops to their house and shakes a room until it cracks. Then foam gushes out, and people slip on it |
| | Tennis ball machine | Keeps the neighbour on the ground for a while, then fills for 42 s |
| | Giant magnet | Strikes metal with lightning, and pulls it over the fence |
| By phone | Crane with a wrecking ball | Swings three times, and every hit shakes the whole wall. You choose the height |
| | Water truck | Floods the garden. Soft ground lets the house sink |
| | Pizza delivery | The neighbour goes to the door for 8 seconds |
| Animals | Dog | Steals a tool or a repair plank |
| | Goats | Eat wooden walls. Brick is safe, so at a brick house they eat the pile of planks |
| | Bees | Chase the neighbour out of one room |

**Rules for every tool [C]**
- Each tool has an effect of its own: an explosion, a gas, an acid or something else that nobody mixes up **[T]**. The strong effects come with long waits **[T]**. The list is `BurstKind` in `wars_core` and `CloudKind` in `wars_tools`.
- Each tool has one clear use and one clear answer to it.
- An attack that breaks more than a small hole gives a warning of at least 2 seconds, with sound and picture.
- Both sides use the same tools with the same rules.

### 5.3 Defence

| Item | What it does | |
|---|---|---|
| Planks | Close a hole and join the wall again. Hold a key for 2 s. You carry three from the pile in the garden | [T] planks, [C] numbers |
| Support | Holds up a cracking room. Hold a key for 3 s | [T] support, [C] numbers |
| Mattress | Stops things that fly. Tears after five hits | [T] mattress, [C] numbers |
| Mirror | Sends a laser back. A rock breaks it | [T] mirror, [C] the rest |

A room that has fallen stays lost **[T]**. Planks and supports are free. Every other defence and support tool, also the mattress and the mirror, uses one of your ten places **[T]**.

**Blocks at the right moment [T].** Most defence tools need a click just before the hit. From 0.5 to 0.1 s before, the block is perfect and the tool does its best trick. Up to 1 s before, it still helps. A block pays 1 to 25 coins, at most 150 in a fight **[C]**. The rules are in `crates/wars_tools/src/attack.rs`, and every new thing that flies has to answer the questions in `load.rs`.

| New tool | What it does |
|---|---|
| Trampoline | Defence. Shoots up on long springs and sends back what falls from above, even a piano. Then it rests for 45 s after something large, else 20 s |
| Paint balloon | Support. Breaks nothing. The next shot of each machine goes to the paint, and family attacks it for 20 s. Whoever is hit cannot use their hands for 2 s |
| Butterfly net | Defence. Catches up to three small things that fly, and bees. Then you throw them back |
| Rug | Defence. You roll it out and pull it away under mowers, washing machines, bowling balls and animals. They tumble back over the fence |
| Cardboard house | Defence. Needs no timing. One in three shots of machines and new targets of the neighbour goes for it, until it falls apart |
| Barbecue | Support. A sausage that comes off golden, 6 to 8 s after it went on, makes a side quick for 20 s. A burnt one leaves smoke in which nobody can aim at you |
| Remote-controlled car | Support. You stand still and steer it below the fence with the walking keys. It brings home up to three of their stones, potatoes, rockets or the pile of planks |
| Party speaker | Support. For as long as you click on the beat, up to 8 s, the neighbour has to dance and has no hand free |

The design of all eight: `docs/superpowers/specs/2026-12-26-one-tool-family-design.md`.

## 6. Money and the shop

- Damage to their house earns coins at once **[T]**.
- Phone calls cost coins during the fight. So you choose between a big attack now and more money for the shop **[T]**.
- Between fights you buy and improve tools. They stay yours **[T]**.
- If you lose, you keep your tools and the coins you have left **[T]**.
- Every fight starts with 0 coins, so savings never decide it. The coins you have left go home with you, won or lost. A win adds the prize for that house. Leaving or starting again pays nothing **[C]**.
- You are not stuck to one set of weapons at the beginning **[T]**. You start with rocks and 300 coins, and seven tools for 60 to 250 coins are for sale before the first fight. So you choose about two or three of them yourself **[C]**.
- When you beat a neighbour, their favourite tool comes into the shop. Other tools come after a number of wins **[C]**.
- An improvement makes a tool ready sooner, cheaper to call or tougher, or gives more of it. It never makes a hit stronger **[C]**.
- You can fight a beaten neighbour again for 25% of the pay **[C]**.

**Free play** is a second mode on the title screen **[T]**. Every house is open, and every tool is there with all its improvements. Every tool comes along **[T]**. Only machines stand in the garden, which has room for five, so you choose those. Calls cost nothing **[C]**. It earns no coins and unlocks nothing, so it never touches the real progress **[C]**.

The goods and prices are in `crates/wars_levels/data/shop.json`. A new tool goes in there with the same name as in `wars_tools`.

A test must prove that each neighbour can be beaten with the tools that a player can own by then.

## 7. The neighbours

Each has a favourite tool and a weak point **[T]**. The list below is **[C]**, except the gardener, who comes from Tomasz's agreed example.

| # | House | Who | Favourite tool | Weak point |
|---|---|---|---|---|
| 1 | Garden shed, now a full house | Homeowner | Rocks | Never repairs |
| 2 | Cabin | Camper | Giant slingshot | Wooden walls, slow to step aside |
| 3 | Brick cottage | Pensioner | Catapult | Stays next to the machine |
| 4 | Bungalow | Dog owner | Dog, tennis ball machine | Runs after a dog that you distract |
| 5 | Beach house | Surfer | Potato cannon, hose | Long breaks to fill the cannon |
| 6 | Garden villa | Gardener | Water truck | Forgets to repair |
| 7 | Town house | TV fan | Laser | A mirror |
| 8 | Farmhouse | Farmer | Moles, goats, lawnmower | A hose scares the animals away |
| 9 | Glass villa | Millionaire | Plane, crane | Glass walls |
| 10 | Mansion | Pest controller | Everything | None that stays the same |

**How the neighbour behaves**
- They walk, aim, repair, hide and place shields **[T]**. They use the same moves as you, so they can't cheat **[C]**.
- They aim badly at first and better with each shot at the same place. A move or a shield makes them start again **[C]**.
- They start only one large attack at a time **[C]**.
- They react to your work: they run from a shadow, and they repair the room that is weakest **[C]**.
- Harder neighbours decide faster and use more tools. They don't get stronger tools than you can buy **[C]**.

## 8. Speed

The limits stay as they are in `tests/web/budgets.json`.

| Item | Limit |
|---|---|
| Download, compressed | 3 MB |
| First frame at 25 Mbit/s | 3 s |
| Work of the game in each frame, 95% of frames | 8 ms |
| Slowest frame of a fall | 33 ms |
| Whole screen | 150,000 triangles, 100 draw calls |

- Both houses together have at most 1,800 pieces, as many as the old mansion. Measured on 23 December: the mansion falls with 5.8 ms or less in 95% of physics steps on a cloud computer, outside the browser.
- Both houses share the limit of 250 moving bodies.
- The new, more detailed look must fit into the same triangle limit. The two houses, the gardens and two people share it.
- Not measured yet: two houses that fall at the same time in the browser.

## 9. Parts of the program

| Crate | What happens to it |
|---|---|
| `wars_core` | Stays. Adds `Side`: you or the neighbour |
| `wars_sim` | Changes: two houses, breaking by room, furniture, a person who walks, damage for each side |
| `wars_tools` (new) | Every tool, shield and repair, as rules without a browser |
| `wars_rival` (new) | The neighbour: decides what to do. Reuses the way finding of `mole_guards` |
| `wars_gear` | Changes: shop, coins, saves, the ten places |
| `wars_levels` | Changes: ten equal houses, ten neighbours, one plot for two houses |
| `wars_homes`, `wars_art`, `wars_render` | Stay. New: machines, tools, hands, more detail |
| `wars_feel` | Keeps camera and slow motion |
| `wars_guide` | Keeps the way to show hints. All texts are new |
| `wars_ui` | Changes: damage of both houses, coins, tools, phone, aiming |
| Audio crates | Keep house, impact and music. New tool sounds |
| `wars_app` | Joins all parts |

**Rules between the parts**
- `wars_sim` alone changes houses and soil. Tools send it requests: hit here with this size and power, dig here, flood here, hold this room.
- The keyboard and the neighbour's decisions both become the same `Intent`. `wars_tools` does not know who sent it.
- `wars_sim` and `wars_tools` report events. Sound, dust, interface and coins read them.
- The step is fixed, random numbers are seeded, and rules never read the clock.
- Crate names start with `wars_`.

## 10. What we remove

Tomasz agreed to this list **[T]**. The foundation thread does it in small steps, and the game keeps working after each one.

| Goes | Changes | Stays |
|---|---|---|
| Digging and crawling as the mole, and the mole's paws | Houses and collapse | Drawing engine and cartoon style |
| Claws, sonar, tunnel map, vibration sensor, quiet paws | Shop, saves and menus | Furniture and garden models |
| The guards' hunt for the mole | Sound and music | Fast loading and speed limits |
| Fleeing residents | Homeowner, gardener, pest controller and residents become neighbours | One kind of soil that can be dug, for moles, bangs and floods |
| Pipes, cables and blackouts | The dog becomes a tool | |
| The different soils | Hints get new texts | |
| Sounds, hints and tests for all of these | | |

Old saves are not carried over, because every item in them is gone **[C]**.

## 11. Steps

### Step 1: is it fun?
One fight against one neighbour, with rocks, the catapult and the plane **[T]**.

| Part | Role | Needs |
|---|---|---|
| Two equal houses on one plot, a walking person, rocks, the end of a fight, removal of the old game | Engine and performance | Nothing |
| Breaking by room, furniture that falls | Physics and destruction | Nothing |
| House of 10 x 8 m with two floors, stairs and inner doors, as level data | Game designer | Nothing |
| Aiming, catapult, plane, planks and supports in `wars_tools` | Gameplay | The plot and the rocks, to try it in the game |
| The neighbour in `wars_rival` | Enemy AI | The plot. Can start with its own tests |
| Catapult, plane, piano, hands and fence, and the more detailed look | Graphics | Nothing |
| Damage of both houses, coins, phone and tool display | Interface | Nothing |
| Sounds for throwing, the catapult, the plane and warnings | Audio | Nothing |
| A scripted player that can win and lose a fight, speed with two houses | Testing | The first playable build |

**Done when:** Tomasz plays the fight and says that it is fun. Other tools and neighbours wait for this **[T]**.

**What to try in this play test**
- Throw rocks for a minute. Do hits feel strong enough?
- Break one corner of the house. Does it fall in parts, and can you see why?
- Let the neighbour attack. Did you see each big hit coming?
- Did you ever have nothing to do, or too much to do?

### Step 2: the full loop
- Potato cannon, laser and moles
- Mattress and mirror
- Neighbours 1 to 3, shop and saves
- **Done when:** a new player beats three neighbours without help and wants to fight the fourth.

### Step 3: variety
- Neighbours 4 to 7, with the tools they like
- **Done when:** each new neighbour makes the player change their plan. This can be the first release, if Tomasz wants it.

### Step 4: the rest
- Neighbours 8 to 10 and all other tools
- **Done when:** the last fight stays inside the speed limits.

### Step 5: finish
- Balance with people who have not seen the game
- Check the name again, test all browsers and put the game online. Tomasz chooses the place

## 12. Risks

| Risk | What we do |
|---|---|
| Breaking by room looks wrong or too slow | It is the first physics task. Test it on the cottage before all houses |
| Two detailed houses are too slow to draw | Measure in step 1. Take detail from far things first |
| Stairs and rubble trap the player | A key that puts you back in the garden |
| The neighbour is boring or unfair | Play test after step 1, before ten of them exist |
| Too many tools feel the same | Each tool must have a use that no other tool has. If not, it goes |
| A similar game exists: NEIGHBORS: Suburban Warfare, where players fight online | Houses that really fall apart are our main difference |

## 13. Left to the builder

- Names and folders inside each crate
- Exact strengths, prices, times and speeds, after play tests
- The look of effects, inside the art direction
