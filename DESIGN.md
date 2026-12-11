# Button Game — Design

A top-down, grid-based co-op survival game. A team defends a button in the centre of the map from waves of zombies. Every so often the button activates, and if nobody presses it in time, everyone loses. Teams compete for the longest survival time.

**Game jam scope:** local co-op. 2–4 players share one screen, each on a gamepad or the keyboard. Online play is the long-term goal and comes after the jam (see [Post-jam: online](#post-jam-online)).

## Design pillars

1. **The button is essential and mostly worthless.** Carrying Press keeps the team alive but costs the carrier half their usefulness. Every team has to decide who pays that cost, or gamble that nobody needs to.
2. **Specialise, then depend on each other.** Most abilities come in primary/support pairs (Ranged + Vision, Melee + Armor, Build + Repair), and Heal supports the whole team, spotting for archers with its wards. Players can cover their own weaknesses or lean on teammates to cover them, for example an archer relying on a spotter.
3. **Build for sightlines, not just safety.** Walls block zombies and vision alike. A fully walled base is blind and, once zombies start chewing, fragile. Windows and doors let builders trade protection for sight and access.

---

## Core loop

1. **Setup.** The player who pressed Start on the title screen spawns next to the button. Anyone else can join at any time during setup by pressing Start on their own device (see [Joining](#joining)). Players walk around and pick abilities freely, with no swap cooldown. No abilities can be used except Press.
2. **Start.** The first press of the button starts the round and the survival timer.
3. **Survive.** Zombies spawn at the edge of the map and close in. The button activates at random intervals; someone must press it before its countdown ends.
4. **Ramp.** Over time, waves get bigger and come closer together, and the button activates more often with shorter countdowns.
5. **Lose.** The round ends when an active button's countdown reaches zero. Score is time survived.
6. **Reset.** All zombies and walls disappear, every player is moved back around the button, the survival time is shown on screen, and the game returns to setup. Players stay joined, so the team can go again straight away.

## The button

| State | Meaning |
|---|---|
| Not yet pressed | Setup phase. Pressing it starts the round. |
| Inactive | Safe. After a random delay, it becomes Active. |
| Active | Counting down to defeat. Pressing it returns it to Inactive. |

- Pressing takes a 2–3 second progress bar, so the presser must stand next to the button uninterrupted.
- Both the inactive delay and the active countdown shrink as the round goes on. The countdown never drops below about 15 seconds.
- Zombies never attack the button. But zombies that reach it loiter there and attack anyone who comes near, which in practice ends the game.
- Every player always sees the button's state and countdown on the HUD.

## Players

- **Two ability slots** (primary and secondary), always shown on the HUD.
- **Learning an ability:** each ability has a plot (a tile) in the ring around the button. Stand on it and hold the slot's action button until the bar fills; the ability goes into that slot.
- **Swap cooldown:** once the round has started, each player can learn a new ability at most once every 30 seconds. There is no cooldown during setup.
- **Death:** a dead player respawns next to the button after 30 seconds, keeping the abilities they had. Dying resets their swap cooldown, so they can swap as soon as they respawn.
- **No friendly fire:** players can't damage each other or their own walls, windows or doors.

## Map and visibility

- The world is an unbounded square grid. Grid-snapped rules: walls sit on tile edges, and attacks, heals and targeting work on whole tiles.
- **Shared fog of war:** the whole team sees whatever any player can see. A tile that no one can see is hidden, and enemies in it can't be targeted.
- **The home area is always visible:** the button, the ring of ability tiles around it, and every tile touching them (a 7×7 block without its corners) are never fogged, even through walls and even with the whole team dead. Players waiting to respawn can see zombies gathering at the button instead of walking into them blind.
- **Each player's sight has two parts:**
  - **Near sight:** the 3×3 block of tiles centred on the player. Tiles in it that a wall cuts off stay hidden.
  - **Ray sight:** rays cast in a 45° cone centred on the player's facing direction, from a point slightly in front of the player's tile, reaching up to 5 tiles. Walls and doors stop rays; windows let them through.
- The Vision ability uses exactly the same rules with bigger numbers (see [Vision](#vision)).

---

## Abilities

| Ability | Type | Pairs with | Summary |
|---|---|---|---|
| Press | Active | — | Press the button. Required to survive. |
| Melee | Active | Armor | Hits all enemies in the 3 tiles in front of you and on your own tile. |
| Armor | Passive | Melee | Halves damage taken. |
| Ranged | Active | Vision | Long-range single-target shot at a visible enemy. |
| Vision | Passive | Ranged | Extends sight range and near sight. |
| Build | Active | Repair | Place walls and upgrade their durability. |
| Repair | Active | Build | Repair walls; add windows and doors, and toggle between them. |
| Heal | Active | (spots for Ranged) | Heals teammates next to you; otherwise plants a ward that extends the team's sight. |

Unless stated otherwise, active abilities that use a progress bar require standing still and facing the same way until it fills. Moving or turning cancels the action, with no partial progress.

### Press
The ability that keeps the team alive. Strategies it creates:

- **Dedicated presser:** safe, but that player only has one useful slot.
- **Multiple pressers:** safer still, at a cost to fighting, healing and building.
- **No presser:** someone swaps Press in when the button activates. Risky: they must reach the Press plot, fill the learning bar, be off swap cooldown, *then* fill the 2–3 second press bar, all before the countdown ends. As countdowns shrink toward 15 seconds, this gets harder.

### Melee
Hits every enemy in a row of three tiles, the tile directly in front of the player and the tiles either side of it, plus the player's own tile (chasing zombies step onto the player's tile to attack). An enemy counts as in a tile if any part of its body overlaps it, not just its centre. This is the main way to kill several zombies at once.

### Armor
Passive. Halves all damage the player takes. Designed for melee players, who spend the most time next to zombies.

### Ranged
- **Aim and release:** holding the button aims. The player can still move while aiming, at half speed, and faces (aims) the way they move; the cone's edges are shown and the enemy that would be hit is outlined. Releasing fires, then a short recovery before the next shot. Pressing the other ability button while aiming cancels.
- Hits one enemy per shot, in the direction the player is facing. Damage lands as the shot is released; the arrow in flight is just for show. With no target, the arrow flies out to full range and misses.
- **Targeting:** rays are cast in a 30° cone centred on the player's facing direction, out to the ranged attack's range. Walls and doors stop these rays; windows don't. An enemy can be targeted only if a ray reaches it **and** its tile is visible to the team.
- Of the targetable enemies, the shot picks the one closest to the centre of the cone, then the nearest.
- Range is longer than a player's normal sight, so archers depend on a spotter or on taking Vision themselves.

### Vision
Passive. Uses the normal sight rules with bigger numbers:

| | Normal | With Vision |
|---|---|---|
| Near sight | 3×3 | 5×5 |
| Ray range | 5 tiles | 10 tiles |

Walls block it exactly as they block normal sight. Designed to pair with Ranged, but also useful for scouting and spotting for the team.

### Build
- Walls are placed on tile edges. A new wall has low health and blocks movement and sight.
- Building on an existing wall upgrades it, up to 3 durability tiers. Building on a tier-3 wall does nothing: the build bar doesn't start.
- An upgrade adds the difference in max health between the two tiers to the wall's current health. Existing damage stays until it's repaired.
- Uses a progress bar. The builder is helpless while building.

**Wall segments.** Each wall segment has a tier, a current health and a variant: solid wall, window or door. The variant only changes what passes through the segment. It never changes the segment's tier or health.

| Variant | Players pass | Zombies pass | Sight and shots pass |
|---|---|---|---|
| Wall | No | No | No |
| Window | No | No | Yes |
| Door | Yes | No | No |

### Repair
Designed as the support ability for a dedicated builder: maintain the base and adapt it. What it does depends on the target:

| Target | Result |
|---|---|
| Damaged wall, window or door | Restores some health (see tuning), up to its tier's max. Damage is always repaired before any conversion. |
| Full-health wall | Installs a **window**: lets sight and arrows through. |
| Full-health window | Converts it to a **door**: blocks sight again; players can walk through, zombies can't. |
| Full-health door | Converts it back to a **window**. |

Windows and doors keep the segment's tier and health. Windows and doors can be toggled back and forth, but nothing ever turns back into a plain wall.

Uses a progress bar, like Build, on the edge the player is facing. It won't start on an empty edge.

Doors let a team seal in the button without walling themselves out of it. Since zombies can't path through doors, a fully sealed base still makes zombies attack walls.

### Heal
The team's support player: keeps teammates alive and, when nobody needs healing, extends the team's sight with wards. It isn't half of a pair, but it naturally partners archers, who need someone to spot for them. Like Repair, what it does depends on the situation:

| Situation | Result |
|---|---|
| A hurt teammate is next to the healer | Heals every hurt teammate next to the healer. |
| Nobody next to the healer needs healing | Plants a **ward** on the healer's own tile, unless that's the button's tile (then the bar doesn't start). On an ability tile the button learns that ability instead, as always. |

- **Omni-directional:** "next to" means touching any tile in the 3×3 block around the healer, including players only partly on one. The healer doesn't have to face anyone.
- The healer can't heal themselves.
- Zombies are never healed.
- Uses a short progress bar. Moving cancels it, as with other bars.

**Wards:**
- A ward gives the whole team sight of the 3×3 block around it. Walls and doors cut off tiles behind them, like near sight; windows don't.
- A ward fades after 45 seconds, showing visibly when it's close to running out.
- Each healer can have 2 wards at once. Planting a third removes their oldest.
- Planting on a tile that already has a ward replaces it, refreshing its 45 seconds, rather than stacking a second ward.
- Zombies ignore wards.

---

## Enemies (zombies)

- Spawn in clusters around a ring centred on the button. The ring's radius is the distance from the button to the furthest wall, plus 8 tiles (just 8 tiles when there are no walls), so zombies always appear outside the base.
- **Waves:** zombies come in waves on a schedule, giving builders down time between them. The first wave arrives 30 seconds after the button is first pressed. After that, each wave starts a set time after the previous one plus a random extra delay, so no two rounds keep quite the same rhythm. The schedule doesn't wait for a wave to be cleared: leftovers stay, and a team that can't keep up gets swamped. A wave comes out over a few seconds as clusters at random points all round the ring. The HUD counts down to the next wave.
- **Wave size** scales linearly with the number of players who joined (fixed for the round, so deaths and disconnects don't shrink it), and grows with difficulty. A safety cap limits how many zombies can be alive at once; while at the cap, the rest of a wave waits to come out.
- **Default target:** pathfind (A*) to the button.
- **Aggro:** if a player comes within a detection radius, switch target to that player.
- **Blocked:** if pathfinding fails (the button is fully enclosed, or a zombie is stuck behind others in a choke point), attack the nearest wall until it breaks.
- **At the button:** loiter until a player enters detection range.
- Attack players, walls, windows and doors alike, but never the button.

The consequence for builders: over-constraining paths makes zombies self-block and start chewing through walls.

## Controls

Each player uses one device: a gamepad, or the keyboard (one keyboard player).

| Action | Keyboard | Gamepad |
|---|---|---|
| Move | WASD | Left stick / D-pad |
| Primary ability | K | A |
| Secondary ability | L | B |
| Start game (title screen) / join (setup) | Enter | Start |
| Quit | Esc | — |
| Toggle fullscreen | F11 | — |
| Toggle fog of war (debug) | 0 | — |
| Toggle god mode (debug): zombies can't hurt players | 9 | — |
| Freeze the button (debug): it never activates and an active countdown pauses | 8 | — |

## Joining

- Pressing Start on the title screen begins setup, and that device becomes player 1.
- During setup, pressing Start on any device that isn't already playing adds a new player next to the button, up to 4 players.
- Once the button is pressed for the first time and the round starts, joining is closed until the next round.
- **Leaving during setup:** a player who has joined can hold Start again to leave. Their character is removed. If everyone leaves, the game returns to the title screen.
- **Disconnects during setup:** treated the same as leaving. The character is removed, and the player can rejoin by holding Start.
- **Hold to join or leave:** joining and leaving both require holding Start (somewhere between 0.5 and 2 seconds, to be tuned), so a quick tap or double-tap never adds or drops a player by accident.
- Each device is a separate player. The keyboard and every gamepad have their own input; they are never merged.
- **Disconnects mid-round:** the player's character stays in the game and stands idle. In practice it soon dies and respawns idle next to the button, where it no longer stretches the shared camera.

### Taking over a character mid-round

After the round starts, a device that isn't controlling anyone can hold Start to take over an existing character. This is the only way to "join" after the round starts; it never adds a new character. Which character it gets:

1. **A character whose controller disconnected:** if SDL reported one or more controllers as removed, the new device takes the character that has been disconnected the longest.
2. **Otherwise, the longest-idle character:** some controllers die without SDL reporting a disconnect (for example, a flat battery on a wireless pad). The game tracks how long each player has given no input. Among characters idle for at least 15 seconds, the new device takes the one idle the longest. The old device loses control of it; if it comes back, it's just another unassigned device.
3. If no character qualifies under either rule, nothing happens.

## Camera (local co-op)

All players share one screen; it never splits. The camera stays centred on the button and only zooms: out only as far as it needs to so that everything the team can see is on screen (every living player with their full sight, and every ward with the area it reveals), and no further. Keeping the centre fixed stops the world sliding around as players move. The game keeps players fairly close to the button, so the zoom should stay manageable.

## Sound

Sound effects are synthesised by `tools/make_sounds.rs` (`cargo run --example make_sounds`), so they carry no licence restrictions. Each plays when its action completes:

| Event | Sound |
|---|---|
| Bow released | Quick "fwip" whoosh |
| New wall built | Solid thunk |
| Wall upgraded | Heavier thunk and a metal clank |
| Damage repaired | Three hammer taps |
| Turned into a window | Glassy clinks |
| Turned into a door | Creaking hinge and latch |
| Teammate healed | Rising chime |
| Ward planted | Magical hum with sparkles |
| Button activates | One low klaxon blast, like an alert on a ship or factory floor |
| Button pressed (including the first press that starts the round) | Chunky click, then a bell ringing out. No sound for pressing an inactive button, since that does nothing |
| Ability learned from a tile | Rising "bwoop" and two bright notes. Only for a new ability: holding on a tile re-learns the same one silently |
| Zombie attacks (a player or a wall) | Growl and hit; 3 variants take turns, and at most one plays every 0.3 s however many zombies attack |

Melee uses `assets/sounds/sword_swing.ogg` and the music is `Cool-Adventure-Intro.mp3`. Where these came from and their licences still need confirming before release.

---

## Tuning values

Numbers the design or code already commits to. Everything marked *TBD* needs a value before it can be built.

| Value | Current |
|---|---|
| Players | 2–4, local |
| Hold Start to join / leave | 0.5–2 s |
| Minimum idle time before takeover | 15 s |
| Swap cooldown | 30 s |
| Respawn time | 30 s |
| Learning bar | 30 frames (1 s at 30 fps) |
| Press bar | 2.5 s (design range 2–3 s) |
| Button countdown, minimum | ~15 s |
| Button countdown, starting | 45 s (placeholder) |
| Button inactive delay (random range, start → end) | 20–40 s → 8–15 s (placeholder) |
| Difficulty ramp (start → full difficulty) | 10 min, linear (placeholder) |
| Armor damage reduction | 50% |
| Vision ray cone | 45° |
| Ranged targeting cone | 30° |
| Wall durability tiers | 3 |
| Near sight (normal / Vision) | 3×3 / 5×5 |
| Ray range (normal / Vision) | 5 / 10 tiles (Vision value under review) |
| Tile size | 20 world units |
| Build bar | 1.5 s (placeholder) |
| Repair bar | 1.5 s, restoring 50 health (placeholder) |
| Heal bar length and amount healed | 1 s, 25 health to each hurt teammate next to the healer (placeholder) |
| Ward size, duration, limit | 3×3 block, 45 s, 2 per healer |
| Always-visible home area | Button and ability tiles plus 1 tile round them (7×7, corners cut) |
| Wall max health by tier (1 / 2 / 3) | 100 / 200 / 300 (placeholder) |
| Ranged range | 14 tiles (placeholder) |
| Ranged damage and recovery | 100 per hit (one shot kills a zombie), 0.6 s recovery after each shot (placeholder) |
| Movement while aiming | half of running speed (placeholder) |
| Zombie spawn ring radius | furthest wall + 8 tiles |
| Player / zombie / wall health and damage | 100 health each, zombie attack 12 (code defaults) |
| Zombie speed, detection radius | *TBD* |
| First wave | 30 s after the first press (placeholder) |
| Wave interval (start → full difficulty) | 60 → 40 s between wave starts, plus a random 0–15 s (placeholder) |
| Wave size | 4 → 12 zombies per joined player (placeholder) |
| Zombies alive at once (cap) | 25 per joined player (placeholder) |
| Zombie spawn clusters | 2–4 zombies, one cluster per second until the wave is out (placeholder) |
| Zombie attack | 12 damage once per second, reach 1 tile (placeholder) |
| Melee | 50 damage per zombie hit (2 hits to kill), 0.4 s recovery after each swing (placeholder) |

## Open questions

None. What's left is the *TBD* numbers in the tuning table, which are best settled by playtesting.

## Post-jam: online

Online co-op stays the long-term target, with teams coordinating over Discord, TeamSpeak or similar. Things to revisit then:

- Each player gets their own camera, so long-range spotting and spreading out matter more.
- Networking model (host-authoritative is the natural fit for shared fog and zombie AI).
- Lobby and joining.
