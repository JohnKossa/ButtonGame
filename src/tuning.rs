//! Gameplay numbers in one place. Most are placeholders until playtesting (see the
//! tuning table in DESIGN.md).

use crate::TICK_RATE;

pub fn seconds(s: f32) -> u32{
	(s * TICK_RATE as f32) as u32
}

/// How long the press bar takes to fill
pub const PRESS_SECONDS: f32 = 2.5;

/// Difficulty ramps linearly from 0 at the round start to 1 after this long
pub const RAMP_SECONDS: f32 = 600.0;

/// Active button countdown at the start of a round, and the floor it shrinks to
pub const COUNTDOWN_START_SECONDS: f32 = 45.0;
pub const COUNTDOWN_MIN_SECONDS: f32 = 15.0;

/// Random range for how long the button stays inactive before activating,
/// at the start of a round and once difficulty has fully ramped
pub const INACTIVE_START_SECONDS: (f32, f32) = (20.0, 40.0);
pub const INACTIVE_END_SECONDS: (f32, f32) = (8.0, 15.0);

/// 0.0 at the round start, rising to 1.0 after RAMP_SECONDS
pub fn difficulty(survival_ticks: u32) -> f32{
	(survival_ticks as f32 / (RAMP_SECONDS * TICK_RATE as f32)).min(1.0)
}

fn lerp(from: f32, to: f32, t: f32) -> f32{
	from + (to - from) * t
}

pub fn countdown_ticks(difficulty: f32) -> u32{
	seconds(lerp(COUNTDOWN_START_SECONDS, COUNTDOWN_MIN_SECONDS, difficulty))
}

/// (min, max) ticks the button stays inactive
pub fn inactive_range_ticks(difficulty: f32) -> (u32, u32){
	(
		seconds(lerp(INACTIVE_START_SECONDS.0, INACTIVE_END_SECONDS.0, difficulty)),
		seconds(lerp(INACTIVE_START_SECONDS.1, INACTIVE_END_SECONDS.1, difficulty)),
	)
}

/// Players
pub const PLAYER_MAX_HEALTH: u32 = 100;
pub const RESPAWN_SECONDS: f32 = 30.0;
/// Fraction of damage a player with Armor takes
pub const ARMOR_DAMAGE_FACTOR: f32 = 0.5;

/// Zombies. Attack damage is Enemy::attack_power().
pub const ZOMBIE_ATTACK_SECONDS: f32 = 1.0;
/// How close (centre to centre) a zombie must be to hit a player or wall
pub const ZOMBIE_REACH_TILES: f32 = 1.0;

/// Zombies spawn on a ring around the button: furthest wall + this many tiles
pub const SPAWN_RING_PADDING_TILES: f32 = 8.0;
/// Zombies come in waves on a schedule, whether or not the last wave is dead.
/// The first wave arrives this long after the button is first pressed, giving builders a head start.
pub const FIRST_WAVE_SECONDS: f32 = 30.0;
/// Time from one wave's start to the next, at the start of a round and at full difficulty,
/// plus a random extra of up to WAVE_JITTER_SECONDS so the schedule varies
pub const WAVE_INTERVAL_SECONDS: (f32, f32) = (60.0, 40.0);
pub const WAVE_JITTER_SECONDS: f32 = 15.0;
/// Zombies per wave for each joined player, at the start of a round and at full difficulty
pub const WAVE_ZOMBIES_PER_PLAYER: (f32, f32) = (4.0, 12.0);
/// A wave arrives as clusters, all round the ring, one cluster this often until it's all out
pub const WAVE_CLUSTER_SECONDS: f32 = 1.0;
pub const SPAWN_CLUSTER_SIZE: (u32, u32) = (2, 4);
/// Safety cap on zombies alive at once, per joined player. While at the cap, the rest of a
/// wave waits to come out.
pub const MAX_ZOMBIES_PER_PLAYER: usize = 25;

/// How many zombies the next wave brings, scaling linearly with the number of joined players
pub fn wave_size(difficulty: f32, players: usize) -> u32{
	(lerp(WAVE_ZOMBIES_PER_PLAYER.0, WAVE_ZOMBIES_PER_PLAYER.1, difficulty) * players.max(1) as f32).round() as u32
}

/// (min, max) ticks from one wave's start to the next
pub fn wave_interval_range_ticks(difficulty: f32) -> (u32, u32){
	let base = lerp(WAVE_INTERVAL_SECONDS.0, WAVE_INTERVAL_SECONDS.1, difficulty);
	(seconds(base), seconds(base + WAVE_JITTER_SECONDS))
}

pub fn max_zombies(players: usize) -> usize{
	MAX_ZOMBIES_PER_PLAYER * players.max(1)
}

/// Melee: damage to each zombie hit, and how long the player is stuck recovering after a swing
pub const MELEE_DAMAGE: u32 = 50;
pub const MELEE_RECOVERY_SECONDS: f32 = 0.4;
/// How many ticks at the start of the recovery the swing is drawn for
pub const MELEE_FLASH_TICKS: u32 = 5;

/// Building: how long the build bar takes, and each wall tier's max health (tier 1 first)
pub const BUILD_SECONDS: f32 = 1.5;
pub const WALL_TIER_HEALTH: [usize; 3] = [100, 200, 300];
pub const MAX_WALL_TIER: u8 = WALL_TIER_HEALTH.len() as u8;

/// Repair: how long the bar takes, and how much health one completed repair restores
pub const REPAIR_SECONDS: f32 = 1.5;
pub const REPAIR_AMOUNT: usize = 50;

/// Zombie AI: how close a living player must be (in tiles) for a zombie to chase them,
/// how many of the nearest walls a blocked zombie tries before giving up, and how long a
/// zombie with nowhere to go waits before re-planning
pub const ZOMBIE_DETECTION_TILES: f32 = 7.0;
pub const ZOMBIE_WALL_CANDIDATES: usize = 4;
pub const ZOMBIE_REPLAN_SECONDS: f32 = 0.5;

/// Ranged: how far a shot reaches (tiles), the width of the aiming cone, damage per hit,
/// recovery after a shot, and how fast the (purely visual) arrow flies in world units per tick
pub const RANGED_RANGE_TILES: f32 = 14.0;
pub const RANGED_CONE_DEGREES: f32 = 30.0;
/// Matches a zombie's health: aiming is slow and a shot only hits one target, so a hit kills
pub const RANGED_DAMAGE: u32 = 100;
pub const RANGED_RECOVERY_SECONDS: f32 = 0.6;
pub const ARROW_SPEED: f32 = 12.0;

/// Speed while aiming a ranged shot, as a fraction of running speed
pub const AIMING_SPEED_FACTOR: f32 = 0.5;

/// Near sight: tiles in every direction around the player that they always see (unless a wall
/// is in the way). 1 = the 3x3 block, 2 = the 5x5 block. Normal, and with Vision.
pub const NEAR_SIGHT_RADIUS: (u8, u8) = (1, 2);

/// Heal: bar length, and health restored to each hurt teammate next to the healer
pub const HEAL_SECONDS: f32 = 1.0;
pub const HEAL_AMOUNT: u32 = 25;

/// Wards (planted by Heal when nobody needs healing): sight radius around the ward (1 = 3x3),
/// how long they last, how many each healer can have, and when they start blinking
pub const WARD_SIGHT_RADIUS: i32 = 1;
/// The home area that is always visible: the button and ability tiles plus this many tiles round
/// each of them (a 7x7 block round the button with its corners cut)
pub const HOME_SIGHT_MARGIN: i32 = 1;
pub const WARD_SECONDS: f32 = 45.0;
pub const WARDS_PER_HEALER: usize = 2;
pub const WARD_WARNING_SECONDS: f32 = 10.0;
