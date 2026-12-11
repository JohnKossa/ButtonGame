use std::collections::{HashMap, HashSet};
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::{Texture, WindowCanvas};

use crate::battle_objects::ability_plots::AbilityPlot;
use crate::battle_objects::ability_icons::AbilityIcons;
use crate::battle_objects::sprites::Sprites;
use crate::battle_objects::battle_player::Ability::{Armor, Blank, Build, ButtonPress, Heal, MeleeAttack, RangeAttack, Repair, Vision};
use crate::battle_objects::battle_player::{Ability, BattlePlayerContext, PlayerState, MAX_PLAYERS};
use crate::battle_objects::buildables::{WallSegment, WallVariant};

/// Shortest gap between zombie attack sounds, however many zombies are attacking
const ZOMBIE_SOUND_GAP_SECONDS: f32 = 0.3;
use crate::battle_objects::button::{Button, ButtonEvent, ButtonState};
use crate::battle_objects::camera::CameraState;
use crate::battle_objects::coordinates::{Direction, GameCoord, GridCoord};
use crate::battle_objects::enemy::{Enemy, EnemyBehavior};
use crate::battle_objects::hud::Hud;
use crate::battle_objects::other_player::OtherPlayer;
use crate::battle_objects::projectiles::FriendlyProjectile;
use crate::battle_objects::ward::Ward;
use crate::game_context::{DebugSettings, GameContext, GameObject};
use crate::input::{get_player_intent_vector, DeviceId, InputManager, InputState};
use crate::screens::start::StartScreenContext;
use crate::sound_manager::{Sfx, SoundManager};
use crate::utils::collisions::line_to_line_intersect;
use crate::utils::pathing::path_to;
use crate::utils::render_utils::{render_text, ui_scale};
use crate::utils::rng::Rng;
use crate::utils::time_utils::format_ticks;
use crate::tuning;
use crate::TICK_RATE;

#[derive(Clone)]
pub enum BattleState{
	Starting,
	Live,
	Finished
}

/// How long a device has been holding Start during setup
#[derive(Clone, Copy)]
pub struct JoinHold{
	pub ticks: u32,
	/// The hold already joined or removed a player; Start must be released before it counts again
	pub done: bool,
}

#[derive(Clone)]
pub struct BattleContext{
	pub state: BattleState,
	pub players: Vec<BattlePlayerContext>,
	pub join_holds: HashMap<DeviceId, JoinHold>,
	pub round_time: u32, //frame count for the battle context
	/// Ticks since the button was first pressed this round. 0 during setup.
	pub survival_ticks: u32,
	/// How long the previous round lasted, shown during setup after a loss
	pub last_survival_ticks: Option<u32>,
	pub rng: Rng,
	/// Ticks until the next wave starts
	pub next_wave_ticks: u32,
	/// Waves started this round (the one coming next is wave_number + 1)
	pub wave_number: u32,
	/// Zombies in the current wave still to come out
	pub wave_remaining: u32,
	/// Ticks until the wave's next cluster may spawn
	pub spawn_cooldown: u32,
	/// Ticks until another zombie attack sound may play
	pub zombie_sound_cooldown: u32,
	pub camera_state: CameraState,
	pub button: Button,
	pub other_players: Vec<OtherPlayer>,
	pub walls: Vec<WallSegment>,
	pub friendly_projectiles: Vec<FriendlyProjectile>,
	pub wards: Vec<Ward>,
	pub enemies: Vec<Enemy>,
	pub ability_plots : Vec<AbilityPlot>
}

impl BattleContext{
	/// Start setup with one player, controlled by the device that pressed Start on the title screen
	pub fn new(player_device: DeviceId) -> BattleContext{
		let mut join_holds = HashMap::new();
		//that device is probably still holding Start; don't let the hold count as a leave
		join_holds.insert(player_device, JoinHold{ticks: 0, done: true});
		BattleContext{
			state: BattleState::Starting,//TODO change this to starting once we have state transitions
			round_time: 0,
			survival_ticks: 0,
			last_survival_ticks: None,
			rng: Rng::from_time(),
			next_wave_ticks: tuning::seconds(tuning::FIRST_WAVE_SECONDS),
			wave_number: 0,
			wave_remaining: 0,
			spawn_cooldown: 0,
			zombie_sound_cooldown: 0,
			players: vec![BattlePlayerContext::new(player_device, 0)],
			join_holds,
			button: Button::new(),
			camera_state: CameraState::new(),
			walls: Vec::new(),
			other_players: Vec::new(),
			friendly_projectiles: Vec::new(),
			wards: Vec::new(),
			//zombies only appear once the round starts
			enemies: Vec::new(),
			ability_plots: vec![
				AbilityPlot{pos:GridCoord{x:-1, y:-2}, ability:MeleeAttack},
				AbilityPlot{pos:GridCoord{x:1,  y:-2}, ability:Armor},
				AbilityPlot{pos:GridCoord{x:2,  y:-1}, ability:RangeAttack},
				AbilityPlot{pos:GridCoord{x:2,  y:1}, ability:Vision},
				AbilityPlot{pos:GridCoord{x:1,  y:2}, ability:Build},
				AbilityPlot{pos:GridCoord{x:-1, y:2}, ability:Repair},
				AbilityPlot{pos:GridCoord{x:-2, y:-1}, ability:ButtonPress},
				AbilityPlot{pos:GridCoord{x:-2, y:1}, ability:Heal}
			],
		}
	}
	pub fn from_game_object(game_object: &GameObject) -> BattleContext{
		let device = game_object.player.map(|p| p.device).unwrap_or(DeviceId::Keyboard);
		BattleContext::new(device)
		//hydrate from save state if one exists
	}

	/// Setup lasts until the button is pressed for the first time
	pub fn in_setup(&self) -> bool{
		matches!(self.button.state, ButtonState::NeverPressed)
	}

	/// Hold Start to join, hold it again to leave. A device that disconnects during setup leaves.
	pub fn update_joins(&mut self, input_manager: &InputManager){
		let hold_ticks_needed = TICK_RATE; //1 second
		self.players.retain(|player| input_manager.is_connected(player.device));
		self.join_holds.retain(|device, _| input_manager.is_connected(*device));
		for (device, input) in input_manager.connected_devices(){
			if !input.btn_start{
				self.join_holds.remove(&device);
				continue;
			}
			let hold = self.join_holds.entry(device).or_insert(JoinHold{ticks: 0, done: false});
			if hold.done{
				continue;
			}
			hold.ticks += 1;
			if hold.ticks < hold_ticks_needed{
				continue;
			}
			hold.done = true;
			if let Some(index) = self.players.iter().position(|player| player.device == device){
				self.players.remove(index);
			}else if self.players.len() < MAX_PLAYERS{
				let slot = (0..MAX_PLAYERS)
					.find(|slot| self.players.iter().all(|player| player.slot != *slot))
					.unwrap_or(0);
				self.players.push(BattlePlayerContext::new(device, slot));
			}
		}
	}

	/// The button countdown ran out: clear the field, gather everyone at the button,
	/// remember the survival time and go back to setup. Players stay joined.
	pub fn reset_after_loss(&mut self){
		self.last_survival_ticks = Some(self.survival_ticks);
		self.survival_ticks = 0;
		self.enemies.clear();
		self.walls.clear();
		self.friendly_projectiles.clear();
		self.wards.clear();
		self.button.reset();
		//anyone holding Start right now must release it before it counts as a join/leave
		self.join_holds.clear();
		self.next_wave_ticks = tuning::seconds(tuning::FIRST_WAVE_SECONDS);
		self.wave_number = 0;
		self.wave_remaining = 0;
		self.spawn_cooldown = 0;
		for player in &mut self.players{
			//also brings dead players back
			player.respawn();
		}
	}

	/// Hurt, living teammates next to this healer: touching any tile of the 3x3 block around the
	/// healer's tile, even partly. The healer never counts, so they can't heal themselves.
	pub fn heal_targets(&self, healer_index: usize) -> Vec<usize>{
		let healer_tile = self.players[healer_index].game_coord.to_grid_coord();
		self.players.iter().enumerate()
			.filter(|(index, player)| *index != healer_index && player.is_alive() && player.health.0 < player.health.1)
			.filter(|(_, player)| {
				(-1..=1).any(|dx| (-1..=1).any(|dy| {
					body_overlaps_tile(player.game_coord, BattlePlayerContext::width(), healer_tile.offset((dx, dy)))
				}))
			})
			.map(|(index, _)| index)
			.collect()
	}

	/// Wards can't go on the button or on an ability tile
	pub fn can_place_ward_at(&self, tile: GridCoord) -> bool{
		tile != self.button.pos && !self.ability_plots.iter().any(|plot| plot.pos == tile)
	}

	/// Whether Heal would do anything for this player right now: heal someone, or plant a ward
	pub fn heal_would_act(&self, healer_index: usize) -> bool{
		!self.heal_targets(healer_index).is_empty()
			|| self.can_place_ward_at(self.players[healer_index].game_coord.to_grid_coord())
	}

	/// A heal bar finished. Heal every hurt teammate next to the healer, or if there are none,
	/// plant a ward on the healer's tile. A ward already on that tile is replaced (so its time
	/// is refreshed), and a healer at their ward limit loses their oldest ward.
	/// Returns the sound for what happened, if anything did.
	pub fn finish_heal(&mut self, healer_index: usize) -> Option<Sfx>{
		let targets = self.heal_targets(healer_index);
		if !targets.is_empty(){
			for index in targets{
				let player = &mut self.players[index];
				player.health.0 = (player.health.0 + tuning::HEAL_AMOUNT).min(player.health.1);
			}
			return Some(Sfx::Heal);
		}
		let healer = &self.players[healer_index];
		let tile = healer.game_coord.to_grid_coord();
		if !self.can_place_ward_at(tile){
			return None;
		}
		let (slot, color) = (healer.slot, healer.color());
		self.wards.retain(|ward| ward.pos != tile);
		while self.wards.iter().filter(|ward| ward.owner_slot == slot).count() >= tuning::WARDS_PER_HEALER{
			let oldest = self.wards.iter().position(|ward| ward.owner_slot == slot).unwrap();
			self.wards.remove(oldest);
		}
		self.wards.push(Ward::new(tile, slot, color));
		Some(Sfx::Ward)
	}

	/// A player released a ranged shot: damage lands on their target immediately, and an arrow
	/// flies out to show it (to full range if there was nothing to hit)
	pub fn fire_arrow(&mut self, player_index: usize, visible_squares: &HashSet<GridCoord>){
		let player = &self.players[player_index];
		let end = match ranged_target(player, &self.enemies, &self.walls, visible_squares){
			Some(target) => {
				let enemy = &mut self.enemies[target];
				enemy.health.0 = enemy.health.0.saturating_sub(tuning::RANGED_DAMAGE);
				enemy.pos
			},
			None => ranged_miss_point(player),
		};
		self.friendly_projectiles.push(FriendlyProjectile::new(player.game_coord, end, player.color()));
		self.enemies.retain(|enemy| enemy.health.0 > 0);
	}

	/// Zombies spawn on a ring around the button, this many tiles out:
	/// the furthest wall's distance plus padding, so they appear outside the base
	pub fn spawn_ring_radius_tiles(&self) -> f32{
		let button = self.button.pos.center();
		let furthest_wall = self.walls.iter()
			.flat_map(|wall| [wall.endpoints.0, wall.endpoints.1])
			.map(|point| point.pythagorean_distance_to(&button))
			.fold(0.0, f32::max);
		furthest_wall / GridCoord::grid_size() as f32 + tuning::SPAWN_RING_PADDING_TILES
	}

	/// While the field is below its target, spawn a cluster at a random point on the ring
	/// Runs the wave schedule: each wave starts on time whether or not the last is dead, and
	/// comes out as clusters at random points round the spawn ring.
	pub fn spawn_zombies(&mut self, difficulty: f32){
		if self.next_wave_ticks > 0{
			self.next_wave_ticks -= 1;
		}else{
			self.wave_number += 1;
			self.wave_remaining += tuning::wave_size(difficulty, self.players.len());
			let (min, max) = tuning::wave_interval_range_ticks(difficulty);
			self.next_wave_ticks = self.rng.range(min, max);
		}
		if self.spawn_cooldown > 0{
			self.spawn_cooldown -= 1;
			return;
		}
		let cap = tuning::max_zombies(self.players.len());
		if self.wave_remaining == 0 || self.enemies.len() >= cap{
			return;
		}
		let (min, max) = tuning::SPAWN_CLUSTER_SIZE;
		let cluster_size = self.rng.range(min, max).min(self.wave_remaining).min((cap - self.enemies.len()) as u32);
		self.wave_remaining -= cluster_size;
		let radius = self.spawn_ring_radius_tiles();
		let angle = (self.rng.range(0, 3599) as f32 / 10.0).to_radians();
		let centre = (
			self.button.pos.x as f32 + radius * angle.cos(),
			self.button.pos.y as f32 + radius * angle.sin(),
		);
		for _ in 0..cluster_size{
			//scatter the cluster over the 3x3 tiles around the chosen point
			let tile = GridCoord{
				x: centre.0.round() as i32 + self.rng.range(0, 2) as i32 - 1,
				y: centre.1.round() as i32 + self.rng.range(0, 2) as i32 - 1,
			};
			self.enemies.push(Enemy::new(tile.center()));
		}
		self.spawn_cooldown = tuning::seconds(tuning::WAVE_CLUSTER_SECONDS);
	}

	/// Zombies hit the nearest living player in reach (no damage in god mode). A zombie that has reached a wall it
	/// was sent to attack hits that wall instead. Broken walls are removed.
	/// Returns how many zombies attacked this tick.
	pub fn zombie_attacks(&mut self, god_mode: bool) -> usize{
		let reach = tuning::ZOMBIE_REACH_TILES * GridCoord::grid_size() as f32;
		let cooldown = tuning::seconds(tuning::ZOMBIE_ATTACK_SECONDS);
		let damage = Enemy::attack_power();
		let BattleContext{enemies, players, walls, ..} = self;
		let mut attacks = 0;
		for enemy in enemies.iter_mut(){
			//count down first, so a zombie attacks exactly once every `cooldown` ticks
			enemy.attack_cooldown = enemy.attack_cooldown.saturating_sub(1);
			enemy.attack_anim = enemy.attack_anim.saturating_sub(1);
			if enemy.attack_cooldown > 0{
				continue;
			}
			let target_player = players.iter_mut()
				.filter(|player| player.is_alive())
				.map(|player| (player.game_coord.pythagorean_distance_to(&enemy.pos), player))
				.filter(|(distance, _)| *distance <= reach)
				.filter(|(_, player)| !wall_between(enemy.pos, player.game_coord, walls))
				.min_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
				.map(|(_, player)| player);
			if let Some(player) = target_player{
				enemy.start_attack(player.game_coord);
				attacks += 1;
				//in god mode the zombie still attacks (and stays on the player), it just does no damage
				if !god_mode{
					player.take_damage(damage);
				}
				enemy.attack_cooldown = cooldown;
				continue;
			}
			let chewing = matches!(&enemy.behavior, EnemyBehavior::AttackWalls(_, _, path) if path.is_empty());
			if !chewing{
				continue;
			}
			let target_wall = walls.iter_mut()
				.filter(|wall| wall.variant.blocks_zombies())
				.map(|wall| {
					let midpoint = GameCoord{x: (wall.endpoints.0.x + wall.endpoints.1.x)/2, y: (wall.endpoints.0.y + wall.endpoints.1.y)/2};
					(midpoint.pythagorean_distance_to(&enemy.pos), wall)
				})
				.filter(|(distance, _)| *distance <= reach)
				.min_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
				.map(|(_, wall)| wall);
			if let Some(wall) = target_wall{
				enemy.start_attack(wall_midpoint(wall));
				attacks += 1;
				wall.health.0 = wall.health.0.saturating_sub(damage as usize);
				enemy.attack_cooldown = cooldown;
			}
		}
		walls.retain(|wall| wall.health.0 > 0);
		attacks
	}

	/// Shared fog of war: every square any living player or ward can see, plus the home area
	pub fn get_visible_squares(&self) -> HashSet<GridCoord>{
		let from_players = self.players.iter().filter(|player| player.is_alive()).flat_map(|player| self.visible_squares_for(player));
		let from_wards = self.wards.iter().flat_map(|ward| self.visible_squares_around(ward.pos, tuning::WARD_SIGHT_RADIUS));
		from_players.chain(from_wards).chain(self.home_squares()).collect()
	}

	/// The home area: the button, the ability tiles around it, and every tile within
	/// `HOME_SIGHT_MARGIN` of any of them (diagonals included). Always visible to the team, walls or
	/// not, so players waiting to respawn can see what's gathering there.
	pub fn home_squares(&self) -> Vec<GridCoord>{
		let m = tuning::HOME_SIGHT_MARGIN;
		let centres = std::iter::once(self.button.pos).chain(self.ability_plots.iter().map(|plot| plot.pos));
		let mut squares = HashSet::new();
		for centre in centres{
			for dx in -m..=m{
				for dy in -m..=m{
					squares.insert(centre.offset((dx, dy)));
				}
			}
		}
		squares.into_iter().collect()
	}

	/// Every tile within `radius` of `centre` (a square block), checked from the centre tile.
	/// Tiles cut off by walls or doors stay hidden; windows don't block. Used for a player's
	/// near sight and for wards.
	fn visible_squares_around(&self, centre: GridCoord, radius: i32) -> HashSet<GridCoord>{
		let mut visible = HashSet::new();
		for dx in -radius..=radius{
			for dy in -radius..=radius{
				let square = centre.offset((dx, dy));
				if !line_blocked(centre.center(), square.center(), &self.walls, |wall| wall.variant.blocks_sight()){
					visible.insert(square);
				}
			}
		}
		visible
	}

	/// What one player can see: near sight (the block of tiles around them) plus ray sight
	/// (the cone in front of them). Tiles a wall or door cuts off stay hidden; windows don't.
	fn visible_squares_for(&self, player: &BattlePlayerContext) -> HashSet<GridCoord>{
		let player_square = player.game_coord.to_grid_coord();
		let sight_blocked = |from: GameCoord, square: &GridCoord| line_blocked(from, square.center(), &self.walls, |wall| wall.variant.blocks_sight());
		//near sight: the block of tiles around the player
		let mut visible = self.visible_squares_around(player_square, player.near_sight_radius() as i32);

		//ray sight: a cone widening by a tile on each side per tile of distance, built facing
		//north then turned to the way the player is facing
		let mut cone = Vec::new();
		for y in 1..=player.get_vision_range() as i32{
			cone.push(GridCoord{x: 0, y: -y});
			for x in 1..=y{
				cone.push(GridCoord{x: -x, y: -y});
				cone.push(GridCoord{x, y: -y});
			}
		}
		let turned = cone.into_iter().map(|offset| match player.snapped_facing_vector{
			Direction::North => offset,
			Direction::South => GridCoord{x: offset.x, y: -offset.y},
			Direction::West => GridCoord{x: offset.y, y: offset.x},
			Direction::East => GridCoord{x: -offset.y, y: offset.x},
		});
		//rays start slightly in front of the centre of the player's tile
		let forward = (GridCoord::grid_size() as f32 * 0.4) as i32;
		let centre = player_square.center();
		let ray_origin = match player.snapped_facing_vector{
			Direction::North => GameCoord{x: centre.x, y: centre.y - forward},
			Direction::South => GameCoord{x: centre.x, y: centre.y + forward},
			Direction::West => GameCoord{x: centre.x - forward, y: centre.y},
			Direction::East => GameCoord{x: centre.x + forward, y: centre.y},
		};
		for offset in turned{
			let square = player_square.offset((offset.x, offset.y));
			if !visible.contains(&square) && !sight_blocked(ray_origin, &square){
				visible.insert(square);
			}
		}
		visible
	}

	pub fn get_learning_time(&self) -> u32{
		30
	}

	pub fn handle_tick(game_obj: &mut GameObject, input_manager: &InputManager, my_sound_manager: &mut SoundManager){
		let god_mode = game_obj.debug.god_mode;
		let button_frozen = game_obj.debug.button_frozen;
		let GameContext::Battle(battle_context) = &mut game_obj.phase else {unreachable!("Game object is not in Battle phase")};
		battle_context.round_time += 1;
		let learning_timer = battle_context.get_learning_time();

		//players can only join or leave during setup, before the button is first pressed
		if battle_context.in_setup(){
			battle_context.update_joins(input_manager);
			if battle_context.players.is_empty(){
				//everyone left: back to the title screen
				game_obj.player = None;
				game_obj.phase = GameContext::StartScreen(StartScreenContext::new());
				return;
			}
		}

		//check collisions for all players
		for battle_player in &mut battle_context.players{
			resolve_player_collisions(battle_player, &battle_context.walls);
		}

		//check collisions for all enemies
		for enemy in &mut battle_context.enemies{
			let enemy_grid_corner_coords = [
				enemy.pos.to_grid_coord().top_left(),
				enemy.pos.to_grid_coord().top_right(),
				enemy.pos.to_grid_coord().bottom_right(),
				enemy.pos.to_grid_coord().bottom_left()
			];
			let top_wall: Option<&WallSegment> = battle_context.walls.iter().filter(|wall| wall.variant.blocks_zombies()).find(|wall| {
				let wall_corners = (wall.endpoints.0, wall.endpoints.1);
				return (enemy_grid_corner_coords[0] == wall_corners.0 && enemy_grid_corner_coords[1] == wall_corners.1) || (enemy_grid_corner_coords[0] == wall_corners.1 && enemy_grid_corner_coords[1] == wall_corners.0);
			});
			let right_wall: Option<&WallSegment> = battle_context.walls.iter().filter(|wall| wall.variant.blocks_zombies()).find(|wall| {
				let wall_corners = (wall.endpoints.0, wall.endpoints.1);
				return (enemy_grid_corner_coords[1] == wall_corners.0 && enemy_grid_corner_coords[2] == wall_corners.1) || (enemy_grid_corner_coords[1] == wall_corners.1 && enemy_grid_corner_coords[2] == wall_corners.0);
			});
			let bottom_wall: Option<&WallSegment> = battle_context.walls.iter().filter(|wall| wall.variant.blocks_zombies()).find(|wall| {
				let wall_corners = (wall.endpoints.0, wall.endpoints.1);
				return (enemy_grid_corner_coords[2] == wall_corners.0 && enemy_grid_corner_coords[3] == wall_corners.1) || (enemy_grid_corner_coords[2] == wall_corners.1 && enemy_grid_corner_coords[3] == wall_corners.0);
			});
			let left_wall: Option<&WallSegment> = battle_context.walls.iter().filter(|wall| wall.variant.blocks_zombies()).find(|wall| {
				let wall_corners = (wall.endpoints.0, wall.endpoints.1);
				return (enemy_grid_corner_coords[3] == wall_corners.0 && enemy_grid_corner_coords[0] == wall_corners.1) || (enemy_grid_corner_coords[3] == wall_corners.1 && enemy_grid_corner_coords[0] == wall_corners.0);
			});
			let enemy_collisions = enemy.get_collisions(top_wall, right_wall, bottom_wall, left_wall);
			if enemy_collisions.0{
				//snap enemy to bottom of top wall
				enemy.pos.y = top_wall.unwrap().endpoints.0.y + GridCoord::grid_size()/2;
			}
			if enemy_collisions.1{
				//snap enemy to left of right wall
				enemy.pos.x = right_wall.unwrap().endpoints.0.x - GridCoord::grid_size()/2;
			}
			if enemy_collisions.2{
				//snap enemy to top of bottom wall
				enemy.pos.y = bottom_wall.unwrap().endpoints.0.y - GridCoord::grid_size()/2;
			}
			if enemy_collisions.3{
				//snap enemy to right of left wall
				enemy.pos.x = left_wall.unwrap().endpoints.0.x + GridCoord::grid_size()/2;
			}
		}

		match battle_context.state {
			BattleState::Starting => {
				battle_context.state = BattleState::Live;
				//load and start the music loop
				my_sound_manager.register_file("battle-bg", String::from("assets/sounds/Cool-Adventure-Intro.mp3"));
				my_sound_manager.play_registered_looping("bg", "battle-bg").set_volume(0.2);
				my_sound_manager.register_file("sword-swing", String::from("assets/sounds/sword_swing.ogg"));
			},
			BattleState::Live => {
				//TODO check for received moves
				//TODO update world
				battle_context.camera_state.follow_players(&battle_context.players, &battle_context.wards, battle_context.button.pos.center());
				let in_setup = battle_context.in_setup();
				let button_pos = battle_context.button.pos;
				let mut button_pressed = false;
				let mut archers = Vec::new();
				let mut healers = Vec::new();
				//whether Heal would do anything for each player, worked out before anyone moves
				let heal_available: Vec<bool> = (0..battle_context.players.len()).map(|index| battle_context.heal_would_act(index)).collect();
				for (index, battle_player) in battle_context.players.iter_mut().enumerate(){
					let input_state = input_manager.get(battle_player.device);
					let event = update_player(battle_player, input_state, &battle_context.ability_plots, &mut battle_context.walls, learning_timer, button_pos, in_setup, heal_available[index]);
					button_pressed |= event == PlayerEvent::PressedButton;
					if event == PlayerEvent::HealFinished{
						healers.push(index);
					}
					if event == PlayerEvent::FireArrow{
						archers.push(index);
					}
					if event == PlayerEvent::MeleeSwing{
						melee_hit(battle_player, &mut battle_context.enemies, &battle_context.walls);
						if my_sound_manager.is_registered("sword-swing"){
							my_sound_manager.play_registered("melee", "sword-swing").set_volume(0.5);
						}
					}
					if let PlayerEvent::Sound(sound) = event{
						my_sound_manager.effects.play(sound);
					}
				}
				//shots are resolved after everyone has moved, against what the team can see now
				if !archers.is_empty(){
					let visible_squares = battle_context.get_visible_squares();
					for index in archers{
						battle_context.fire_arrow(index, &visible_squares);
						my_sound_manager.effects.play(Sfx::Bow);
					}
				}
				for index in healers{
					if let Some(sound) = battle_context.finish_heal(index){
						my_sound_manager.effects.play(sound);
					}
				}
				battle_context.friendly_projectiles.retain_mut(|arrow| arrow.update());
				battle_context.wards.retain_mut(|ward| ward.update());
				let difficulty = tuning::difficulty(battle_context.survival_ticks);
				if button_pressed && battle_context.button.press(difficulty, &mut battle_context.rng){
					my_sound_manager.effects.play(Sfx::ButtonPress);
				}
				if !battle_context.in_setup(){
					battle_context.survival_ticks += 1;
					if !button_frozen{
						match battle_context.button.update(difficulty){
							ButtonEvent::Lost => {
								battle_context.reset_after_loss();
								return;
							},
							ButtonEvent::Activated => my_sound_manager.effects.play(Sfx::ButtonAlarm),
							ButtonEvent::None => (),
						}
					}
				}
				if !battle_context.in_setup(){
					battle_context.spawn_zombies(difficulty);
				}
				let player_squares: Vec<GridCoord> = battle_context.players.iter().filter(|p| p.is_alive()).map(|p| p.game_coord.to_grid_coord()).collect();
				//TODO handle enemy moves
				let all_enemies = battle_context.enemies.clone();
				for enemy in &mut battle_context.enemies{
					//set again below if the zombie takes a step this tick
					enemy.moving = false;
					match &enemy.behavior{
						EnemyBehavior::Idle => {
							let enemy_coords = all_enemies.iter().map(|enemy| enemy.pos.to_grid_coord()).collect::<Vec<GridCoord>>();
							let plan = plan_zombie(enemy.pos, &player_squares, battle_context.button.pos, &battle_context.walls, &enemy_coords);
							//nowhere to go right now: wait a moment rather than re-planning every tick
							enemy.behavior = plan.unwrap_or(EnemyBehavior::Waiting(tuning::seconds(tuning::ZOMBIE_REPLAN_SECONDS)));
						},
						EnemyBehavior::Waiting(0) => {
							enemy.behavior = EnemyBehavior::Idle;
						},
						EnemyBehavior::Waiting(ticks_left) => {
							enemy.behavior = EnemyBehavior::Waiting(ticks_left - 1);
						},
						EnemyBehavior::WalkToButton(curr, max, _) if curr >= max => {
							enemy.behavior = EnemyBehavior::Idle;
						},
						EnemyBehavior::WalkToButton(curr, max, path)  if curr < max => {
							if let Some(next_square) = path.first(){
								if reached_waypoint(enemy.pos, path) {
									enemy.behavior = EnemyBehavior::WalkToButton(curr + 1, *max, path[1..].to_vec());
								}else{
									//move towards the next square
									let target = next_square.center();
									let enemy_pos = enemy.pos;
									let angle = (target.y as f32 - enemy_pos.y as f32).atan2(target.x as f32 - enemy_pos.x as f32);

									enemy.pos.x += (angle.cos() * Enemy::speed()) as i32;
									enemy.pos.y += (angle.sin() * Enemy::speed()) as i32;
									enemy.behavior = EnemyBehavior::WalkToButton(curr + 1, *max, path.to_vec());
									enemy.walked_towards(target);
								}
							}else{
								enemy.behavior = EnemyBehavior::Idle;
							}
						},
						EnemyBehavior::TargetPlayer(curr, max, _) if curr >= max => {
							enemy.behavior = EnemyBehavior::Idle;
						},
						EnemyBehavior::TargetPlayer(curr, max, path) if curr < max => {
							if let Some(next_square) = path.first(){
								if reached_waypoint(enemy.pos, path) {
									enemy.behavior = EnemyBehavior::TargetPlayer(curr + 1, *max, path[1..].to_vec());
								}else{
									//move towards the next square
									let target = next_square.center();
									let enemy_pos = enemy.pos;
									let angle = (target.y as f32 - enemy_pos.y as f32).atan2(target.x as f32 - enemy_pos.x as f32);
									enemy.pos.x += (angle.cos() * Enemy::speed()) as i32;
									enemy.pos.y += (angle.sin() * Enemy::speed()) as i32;
									enemy.behavior = EnemyBehavior::TargetPlayer(curr + 1, *max, path.to_vec());
									enemy.walked_towards(target);
								}
							}else{
								//println!("Path exhausted");
								enemy.behavior = EnemyBehavior::Idle;
							}
						},
						EnemyBehavior::AttackWalls(curr, max, _) if curr >= max => {
							enemy.behavior = EnemyBehavior::Idle;
						},
						EnemyBehavior::AttackWalls(curr, max, path) if curr < max => {
							if let Some(next_square) = path.first(){
								if reached_waypoint(enemy.pos, path) {
									enemy.behavior = EnemyBehavior::AttackWalls(curr + 1, *max, path[1..].to_vec());
								}else{
									//move towards the next square
									let target = next_square.center();
									let enemy_pos = enemy.pos;
									let angle = (target.y as f32 - enemy_pos.y as f32).atan2(target.x as f32 - enemy_pos.x as f32);

									enemy.pos.x += (angle.cos() * Enemy::speed()) as i32;
									enemy.pos.y += (angle.sin() * Enemy::speed()) as i32;
									enemy.behavior = EnemyBehavior::AttackWalls(curr + 1, *max, path.to_vec());
									enemy.walked_towards(target);
								}
							}else{
								//reached the wall: stay and chew on it (zombie_attacks does the damage).
								//When the time limit runs out it goes Idle and re-paths, which finds
								//the way to the button once the wall is gone.
								enemy.behavior = EnemyBehavior::AttackWalls(curr+1, *max, Vec::new());
							}
						}
						EnemyBehavior::WalkToButton(_, _, _) => {
							todo!("Implement WalkToButton")
						}
						EnemyBehavior::TargetPlayer(_, _, _) => {
							todo!("Implement TargetPlayer")
						}
						EnemyBehavior::AttackWalls(_, _, _) => {
							todo!("Implement AttackWalls")
						}
					}
				}
				let attacks = battle_context.zombie_attacks(god_mode);
				battle_context.zombie_sound_cooldown = battle_context.zombie_sound_cooldown.saturating_sub(1);
				if attacks > 0 && battle_context.zombie_sound_cooldown == 0{
					//a horde attacking at once would be a wall of noise: space the growls out
					my_sound_manager.effects.play(Sfx::ZombieAttack);
					battle_context.zombie_sound_cooldown = tuning::seconds(ZOMBIE_SOUND_GAP_SECONDS);
				}
			},
			BattleState::Finished => (),
		};
	}
}

#[derive(Clone, Copy, Debug)]
pub enum ActionButton {
	Primary,
	Secondary
}

pub fn draw_grid(canvas: &mut WindowCanvas, _background_texture: &Texture, ctx: &BattleContext){
	//starting from the camera position, get the grid square, get the top left corner, keep drawin vertical lines to the left and right until we've drawn 3/4 the width of the screen each direction
	//keep drawing horizontal lines to the top and botton until we've drawn 3/4 of the height of the screen
	let camera = &ctx.camera_state;
	let canvas_dimensions = canvas.output_size().unwrap();
	canvas.set_draw_color(Color::RGB(32,32,32));
	let start_point = camera.pos.to_grid_coord().top_left().to_display_coord(camera.pos, camera.scale, canvas_dimensions);
	let grid_width = GridCoord::grid_size();
	let mut x_offset = 0;
	while x_offset < (2 * canvas_dimensions.0 ){
		//draw a vertical line that's 120% of the height
		canvas.draw_line(Point::new(start_point.x + x_offset as i32, 0), Point::new(start_point.x + x_offset as i32, canvas_dimensions.1 as i32)).unwrap();
		canvas.draw_line(Point::new(start_point.x - x_offset as i32, 0), Point::new(start_point.x - x_offset as i32, canvas_dimensions.1 as i32)).unwrap();
		x_offset = x_offset + (grid_width as f32 * camera.scale) as u32;
	}
	let mut y_offset = 0;
	while y_offset < (2 * canvas_dimensions.1){
		canvas.draw_line(Point::new(0, start_point.y + y_offset as i32), Point::new(canvas_dimensions.0 as i32, start_point.y + y_offset as i32)).unwrap();
		canvas.draw_line(Point::new(0, start_point.y - y_offset as i32), Point::new(canvas_dimensions.0 as i32, start_point.y - y_offset as i32)).unwrap();
		y_offset = y_offset + (grid_width as f32 * camera.scale) as u32;
	}
}

pub trait BattleRenderable{
	fn render(&self, canvas: &mut WindowCanvas, background_texture: &Texture, ctx: &BattleContext);
}

/// Zombies the team can see: those on a tile some living player can see. With fog of war
/// off (debug), every zombie.
pub fn visible_enemies<'a>(ctx: &'a BattleContext, visible_squares: &HashSet<GridCoord>, fog_of_war: bool) -> Vec<&'a Enemy>{
	ctx.enemies.iter()
		.filter(|enemy| !fog_of_war || visible_squares.contains(&enemy.pos.to_grid_coord()))
		.collect()
}

pub fn render_battle(canvas: &mut WindowCanvas, background_texture: &Texture, ctx: &BattleContext, debug: DebugSettings, icons: &AbilityIcons, sprites: &Sprites){
	let canvas_size = canvas.output_size().unwrap();
	canvas.clear();
	canvas.set_draw_color(Color::RGB(0,0,16));
	canvas.fill_rect(Rect::new(0,0, canvas_size.0, canvas_size.1)).unwrap();
	//canvas.copy(background_texture, None, None).expect("Couldn't draw background texture.");
	draw_grid(canvas, background_texture, ctx);

	for wall in &ctx.walls{
		wall.render(canvas, background_texture, ctx);
	}
	let visible_squares = ctx.get_visible_squares();
	let shade_size = (GridCoord::grid_size() as f32 * 0.6 * ctx.camera_state.scale) as u32;
	for visible_grid_square in &visible_squares{
		canvas.set_draw_color(Color::RGB(32, 32, 32));
		canvas.fill_rect(
			Rect::from_center(
				visible_grid_square.center().to_display_coord(
					ctx.camera_state.pos,
					ctx.camera_state.scale,
					canvas_size
				),
				shade_size,
				shade_size
			)
		).unwrap();
	}
	ctx.button.render(canvas, background_texture, ctx);
	for ward in &ctx.wards{
		ward.render(canvas, background_texture, ctx);
	}
	for ability_plot in &ctx.ability_plots{
		ability_plot.render(canvas, background_texture, ctx);
		ability_plot.render_icon(canvas, ctx, icons);
	}
	//heroes and zombies together, from the top of the screen down, so whoever is nearer the
	//bottom overlaps whoever is behind them
	enum Character<'c>{ Hero(&'c BattlePlayerContext), Zombie(&'c Enemy) }
	let mut characters: Vec<(i32, Character)> = ctx.players.iter()
		.filter(|player| player.is_alive())
		.map(|player| (player.game_coord.y, Character::Hero(player)))
		.chain(visible_enemies(ctx, &visible_squares, debug.fog_of_war).into_iter().map(|enemy| (enemy.pos.y, Character::Zombie(enemy))))
		.collect();
	characters.sort_by_key(|(y, _)| *y);
	for (_, character) in &characters{
		match character{
			Character::Hero(player) => player.render_sprite(canvas, ctx, sprites),
			Character::Zombie(enemy) => enemy.render_sprite(canvas, ctx, sprites),
		}
	}
	for player in &ctx.players{
		player.render_effects(canvas, ctx);
	}
	render_aiming(canvas, ctx, &visible_squares, canvas_size);
	for arrow in &ctx.friendly_projectiles{
		arrow.render(canvas, background_texture, ctx);
	}
	for player in &ctx.players{
		let hud = Hud::from_player(player);
		hud.render(canvas, background_texture, ctx);
		hud.render_icons(canvas, icons);
	}
	render_button_status(canvas, ctx, canvas_size, debug);
	canvas.present();
}
/// A melee swing: every zombie whose body overlaps any of the swing's tiles, and isn't behind
/// a wall, takes damage. Zombies at 0 health are removed.
fn melee_hit(battle_player: &BattlePlayerContext, enemies: &mut Vec<Enemy>, walls: &[WallSegment]){
	let tiles = battle_player.melee_tiles();
	for enemy in enemies.iter_mut(){
		let overlaps_swing = tiles.iter().any(|tile| zombie_overlaps_tile(enemy, *tile));
		if overlaps_swing && !wall_between(battle_player.game_coord, enemy.pos, walls){
			enemy.health.0 = enemy.health.0.saturating_sub(tuning::MELEE_DAMAGE);
		}
	}
	enemies.retain(|enemy| enemy.health.0 > 0);
}

/// True if any part of the zombie's body is inside the tile (touching the edge doesn't count)
fn zombie_overlaps_tile(enemy: &Enemy, tile: GridCoord) -> bool{
	body_overlaps_tile(enemy.pos, Enemy::width(), tile)
}

/// True if any part of a square body (centred at `pos`, `width` across) is inside the tile.
/// Touching the edge doesn't count.
fn body_overlaps_tile(pos: GameCoord, width: u32, tile: GridCoord) -> bool{
	let centre = tile.center();
	let reach = GridCoord::grid_size() / 2 + width as i32 / 2;
	(pos.x - centre.x).abs() < reach && (pos.y - centre.y).abs() < reach
}

/// What an idle zombie does next, in order of preference:
/// 1. chase the nearest living player, if one is within detection range and reachable
/// 2. walk to the button, if reachable
/// 3. go and chew on one of the nearest walls it can reach (blocked in, or the base is sealed)
/// Returns None if none of those can be reached right now.
fn plan_zombie(zombie_pos: GameCoord, player_squares: &[GridCoord], button: GridCoord, walls: &Vec<WallSegment>, blocked: &Vec<GridCoord>) -> Option<EnemyBehavior>{
	let zombie_square = zombie_pos.to_grid_coord();
	let nearest_player = player_squares.iter().copied().min_by(|a, b| {
		a.pythagorean_distance_to(&zombie_square).partial_cmp(&b.pythagorean_distance_to(&zombie_square)).unwrap()
	});
	if let Some(player_square) = nearest_player{
		if player_square.pythagorean_distance_to(&zombie_square) <= tuning::ZOMBIE_DETECTION_TILES{
			if let Some(path) = path_to(zombie_square, player_square, walls, blocked){
				return Some(EnemyBehavior::TargetPlayer(0, 150, path));
			}
		}
	}
	if let Some(path) = path_to(zombie_square, button, walls, blocked){
		return Some(EnemyBehavior::WalkToButton(0, 150, path));
	}
	let mut nearest_walls: Vec<&WallSegment> = walls.iter().filter(|wall| wall.variant.blocks_zombies()).collect();
	nearest_walls.sort_by(|a, b| {
		wall_midpoint(a).pythagorean_distance_to(&zombie_pos).partial_cmp(&wall_midpoint(b).pythagorean_distance_to(&zombie_pos)).unwrap()
	});
	for wall in nearest_walls.into_iter().take(tuning::ZOMBIE_WALL_CANDIDATES){
		if let Some(path) = path_to(zombie_square, near_side_tile(wall, zombie_pos), walls, blocked){
			return Some(EnemyBehavior::AttackWalls(0, 150, to_tile_centre(path, zombie_square)));
		}
	}
	None
}

/// An empty path means "already on the target tile". Make it "walk to the centre of the tile
/// you're on" instead, so a zombie that re-plans mid-chew doesn't chew from the tile's edge.
fn to_tile_centre(path: Vec<GridCoord>, zombie_square: GridCoord) -> Vec<GridCoord>{
	if path.is_empty(){
		vec![zombie_square]
	}else{
		path
	}
}

/// Has a zombie reached the next tile of its path? Along the way, entering the tile is enough,
/// so zombies keep moving smoothly. The last tile has to be reached at its centre: that's where
/// a zombie stands to chew a wall, and stopping at the tile's edge would leave it out of reach.
fn reached_waypoint(pos: GameCoord, path: &[GridCoord]) -> bool{
	match path{
		[] => true,
		[last] => pos.pythagorean_distance_to(&last.center()) <= 1.0,
		[next, ..] => pos.to_grid_coord() == *next,
	}
}

fn wall_midpoint(wall: &WallSegment) -> GameCoord{
	GameCoord{x: (wall.endpoints.0.x + wall.endpoints.1.x) / 2, y: (wall.endpoints.0.y + wall.endpoints.1.y) / 2}
}

/// Of the two tiles a wall separates, the one nearer the given point: where a zombie stands to chew it
fn near_side_tile(wall: &WallSegment, from: GameCoord) -> GridCoord{
	let midpoint = wall_midpoint(wall);
	let half = GridCoord::grid_size() / 2;
	let (side_a, side_b) = if wall.endpoints.0.x == wall.endpoints.1.x{
		//vertical wall: tiles to the left and right
		(GameCoord{x: midpoint.x - half, y: midpoint.y}, GameCoord{x: midpoint.x + half, y: midpoint.y})
	}else{
		//horizontal wall: tiles above and below
		(GameCoord{x: midpoint.x, y: midpoint.y - half}, GameCoord{x: midpoint.x, y: midpoint.y + half})
	};
	if side_a.pythagorean_distance_to(&from) <= side_b.pythagorean_distance_to(&from){
		side_a.to_grid_coord()
	}else{
		side_b.to_grid_coord()
	}
}

/// The zombie a ranged shot from this player would hit, as an index into `enemies`. A zombie
/// can be targeted if it is within range and inside the aiming cone, its tile is visible to
/// the team, and no wall or door is in the way (windows let shots through). Of those, the one
/// closest to the centre of the aim wins, then the nearest.
pub fn ranged_target(player: &BattlePlayerContext, enemies: &[Enemy], walls: &[WallSegment], visible_squares: &HashSet<GridCoord>) -> Option<usize>{
	let range = tuning::RANGED_RANGE_TILES * GridCoord::grid_size() as f32;
	let half_cone = (tuning::RANGED_CONE_DEGREES / 2.0).to_radians();
	enemies.iter().enumerate()
		.filter_map(|(index, enemy)| {
			let (dx, dy) = ((enemy.pos.x - player.game_coord.x) as f32, (enemy.pos.y - player.game_coord.y) as f32);
			let distance = (dx * dx + dy * dy).sqrt();
			//facing angles have y pointing up, game coordinates have y pointing down
			let off_aim = if distance < 1.0 { 0.0 } else { angle_between(player.facing_vector, (-dy).atan2(dx)) };
			let targetable = distance <= range
				&& off_aim <= half_cone
				&& visible_squares.contains(&enemy.pos.to_grid_coord())
				&& !line_blocked(player.game_coord, enemy.pos, walls, |wall| wall.variant.blocks_sight());
			targetable.then_some((index, off_aim, distance))
		})
		.min_by(|a, b| a.1.partial_cmp(&b.1).unwrap().then(a.2.partial_cmp(&b.2).unwrap()))
		.map(|(index, _, _)| index)
}

/// Size of the angle between two directions, in radians (0 to PI)
fn angle_between(a: f32, b: f32) -> f32{
	let tau = std::f32::consts::TAU;
	let difference = (a - b).rem_euclid(tau);
	difference.min(tau - difference)
}

/// Where a shot along the player's aim ends if it hits nothing: full range straight ahead
fn ranged_miss_point(player: &BattlePlayerContext) -> GameCoord{
	let range = tuning::RANGED_RANGE_TILES * GridCoord::grid_size() as f32;
	GameCoord{
		x: player.game_coord.x + (player.facing_vector.cos() * range) as i32,
		y: player.game_coord.y - (player.facing_vector.sin() * range) as i32,
	}
}

/// True if a wall that blocks zombies lies on the straight line between two points.
fn wall_between(a: GameCoord, b: GameCoord, walls: &[WallSegment]) -> bool{
	line_blocked(a, b, walls, |wall| wall.variant.blocks_zombies())
}

/// True if a wall matching `blocks` lies on the straight line between two points.
/// Each wall is stretched by one unit at both ends, so a line passing exactly through the
/// corner where two walls meet counts as blocked (no reaching through the seam).
fn line_blocked(a: GameCoord, b: GameCoord, walls: &[WallSegment], blocks: impl Fn(&WallSegment) -> bool) -> bool{
	walls.iter()
		.filter(|wall| blocks(wall))
		.any(|wall| {
			let (start, end) = wall.endpoints;
			let (dx, dy) = ((end.x - start.x).signum(), (end.y - start.y).signum());
			let stretched = ((start.x - dx, start.y - dy), (end.x + dx, end.y + dy));
			line_to_line_intersect((a.into(), b.into()), stretched)
		})
}

/// For each player aiming a ranged shot: the edges of their aiming cone out to full range,
/// and an outline around the zombie they'd hit if they released now
fn render_aiming(canvas: &mut WindowCanvas, ctx: &BattleContext, visible_squares: &HashSet<GridCoord>, canvas_size: (u32, u32)){
	let camera = &ctx.camera_state;
	let range = tuning::RANGED_RANGE_TILES * GridCoord::grid_size() as f32;
	let half_cone = (tuning::RANGED_CONE_DEGREES / 2.0).to_radians();
	for player in ctx.players.iter().filter(|player| matches!(player.state, PlayerState::RangeTargeting)){
		let color = player.color();
		let origin = player.game_coord.to_display_coord(camera.pos, camera.scale, canvas_size);
		//cone edges, dimmed so they don't overpower the field
		canvas.set_blend_mode(sdl2::render::BlendMode::Blend);
		canvas.set_draw_color(Color::RGBA(color.r, color.g, color.b, 110));
		for side in [-1.0, 1.0]{
			let angle = player.facing_vector + side * half_cone;
			let edge = GameCoord{
				x: player.game_coord.x + (angle.cos() * range) as i32,
				y: player.game_coord.y - (angle.sin() * range) as i32,
			};
			canvas.draw_line(origin, edge.to_display_coord(camera.pos, camera.scale, canvas_size)).unwrap();
		}
		canvas.set_blend_mode(sdl2::render::BlendMode::None);

		if let Some(target) = ranged_target(player, &ctx.enemies, &ctx.walls, visible_squares){
			let enemy = &ctx.enemies[target];
			let size = (camera.scale * (Enemy::width() as f32 + 8.0)) as u32;
			let outline = Rect::from_center(enemy.pos.to_display_coord(camera.pos, camera.scale, canvas_size), size, size);
			canvas.set_draw_color(color);
			canvas.draw_rect(outline).unwrap();
			let inner = Rect::from_center(outline.center(), size.saturating_sub(2), size.saturating_sub(2));
			canvas.draw_rect(inner).unwrap();
		}
	}
}

/// Text along the bottom of the screen that every player can see: setup instructions and
/// the last survival time, or the round timer and the button countdown.
/// Also warnings in the corner while debug switches are on: "FOG OFF", "BUTTON FROZEN" and "GOD MODE".
fn render_button_status(canvas: &mut WindowCanvas, ctx: &BattleContext, canvas_size: (u32, u32), debug: DebugSettings){
	let ttf_context = sdl2::ttf::init().unwrap();
	let ui = ui_scale(canvas_size);
	let font_size = (48.0 * ui) as u16;
	//render_text stretches text to fit its box, so size boxes by character count.
	//Sizes are at the reference window height and scale with the window.
	let mut centred_line = |text: &str, color: Color, line_height: u32, from_bottom: i32|{
		let line_height = (line_height as f32 * ui) as u32;
		let width = text.len() as u32 * line_height * 11 / 20;
		let rect = Rect::new((canvas_size.0 as i32 - width as i32) / 2, canvas_size.1 as i32 - (from_bottom as f32 * ui) as i32, width, line_height);
		render_text(canvas, &ttf_context, text, font_size, color, rect);
	};
	match ctx.button.state{
		ButtonState::NeverPressed => {
			if let Some(ticks) = ctx.last_survival_ticks{
				centred_line(&format!("Survived {}", format_ticks(ticks)), Color::YELLOW, 56, 150);
			}
			centred_line("Hold Start to join or leave. Press the button to begin.", Color::WHITE, 32, 60);
		},
		ButtonState::Inactive{..} => {
			centred_line(&format!("Time {}", format_ticks(ctx.survival_ticks)), Color::WHITE, 40, 70);
		},
		ButtonState::Active{ticks_left} => {
			let seconds_left = (ticks_left + TICK_RATE - 1) / TICK_RATE;
			centred_line(&format!("PRESS THE BUTTON! {}", seconds_left), Color::RED, 48, 80);
		},
	}
	if let Some((text, incoming)) = wave_status(ctx){
		let color = if incoming { Color::RGB(255, 140, 0) } else { Color::RGB(200, 200, 200) };
		centred_line(&text, color, 30, 118);
	}
	//debug warnings stack up from the bottom-right corner
	let mut labels = Vec::new();
	if !debug.fog_of_war{
		labels.push("FOG OFF");
	}
	if debug.button_frozen{
		labels.push("BUTTON FROZEN");
	}
	if debug.god_mode{
		labels.push("GOD MODE");
	}
	for (row, label) in labels.iter().enumerate(){
		let (w, h) = ((label.len() as f32 * 17.0 * ui) as u32, (30.0 * ui) as u32);
		let y = canvas_size.1 as i32 - (h as i32 + (10.0 * ui) as i32) * (row as i32 + 1);
		let rect = Rect::new(canvas_size.0 as i32 - w as i32 - (10.0 * ui) as i32, y, w, h);
		render_text(canvas, &ttf_context, label, font_size, Color::MAGENTA, rect);
	}
}

/// The wave line above the round timer, and whether a wave is coming out right now.
/// None during setup.
fn wave_status(ctx: &BattleContext) -> Option<(String, bool)>{
	if ctx.in_setup(){
		None
	}else if ctx.wave_remaining > 0{
		Some((format!("Wave {} incoming!", ctx.wave_number), true))
	}else{
		Some((format!("Wave {} in {}", ctx.wave_number + 1, format_ticks(ctx.next_wave_ticks + TICK_RATE - 1)), false))
	}
}

/// Push a player back out of any wall they've moved into. Doors don't block players.
fn resolve_player_collisions(battle_player: &mut BattlePlayerContext, walls: &[WallSegment]){
	let player_grid_corner_coords = [
		battle_player.game_coord.to_grid_coord().top_left(),
		battle_player.game_coord.to_grid_coord().top_right(),
		battle_player.game_coord.to_grid_coord().bottom_right(),
		battle_player.game_coord.to_grid_coord().bottom_left()
	];
	//find wall above player if one exists
	let top_wall: Option<&WallSegment> = walls.iter().filter(|wall| wall.variant.blocks_players()).find(|wall| {
		let wall_corners = (wall.endpoints.0, wall.endpoints.1);
		return (player_grid_corner_coords[0] == wall_corners.0 && player_grid_corner_coords[1] == wall_corners.1) || (player_grid_corner_coords[0] == wall_corners.1 && player_grid_corner_coords[1] == wall_corners.0);
	});
	let right_wall: Option<&WallSegment> = walls.iter().filter(|wall| wall.variant.blocks_players()).find(|wall| {
		let wall_corners = (wall.endpoints.0, wall.endpoints.1);
		return (player_grid_corner_coords[1] == wall_corners.0 && player_grid_corner_coords[2] == wall_corners.1) || (player_grid_corner_coords[1] == wall_corners.1 && player_grid_corner_coords[2] == wall_corners.0);
	});
	let bottom_wall: Option<&WallSegment> = walls.iter().filter(|wall| wall.variant.blocks_players()).find(|wall| {
		let wall_corners = (wall.endpoints.0, wall.endpoints.1);
		return (player_grid_corner_coords[2] == wall_corners.0 && player_grid_corner_coords[3] == wall_corners.1) || (player_grid_corner_coords[2] == wall_corners.1 && player_grid_corner_coords[3] == wall_corners.0);
	});
	let left_wall: Option<&WallSegment> = walls.iter().filter(|wall| wall.variant.blocks_players()).find(|wall| {
		let wall_corners = (wall.endpoints.0, wall.endpoints.1);
		return (player_grid_corner_coords[3] == wall_corners.0 && player_grid_corner_coords[0] == wall_corners.1) || (player_grid_corner_coords[3] == wall_corners.1 && player_grid_corner_coords[0] == wall_corners.0);
	});
	let player_collisions = battle_player.get_collisions(top_wall, right_wall, bottom_wall, left_wall);
	if player_collisions.0{
		//snap player to bottom of top wall
		battle_player.game_coord.y = top_wall.unwrap().endpoints.0.y + GridCoord::grid_size()/2;
	}
	if player_collisions.1{
		//snap player to left of right wall
		battle_player.game_coord.x = right_wall.unwrap().endpoints.0.x - GridCoord::grid_size()/2;
	}
	if player_collisions.2{
		//snap player to top of bottom wall
		battle_player.game_coord.y = bottom_wall.unwrap().endpoints.0.y - GridCoord::grid_size()/2;
	}
	if player_collisions.3{
		//snap player to right of left wall
		battle_player.game_coord.x = left_wall.unwrap().endpoints.0.x + GridCoord::grid_size()/2;
	}
}

/// Advance one player's state machine (moving, learning, building, ...) from their device's input
fn update_player(battle_player: &mut BattlePlayerContext, input_state: &InputState, ability_plots: &[AbilityPlot], walls: &mut Vec<WallSegment>, learning_timer: u32, button_pos: GridCoord, in_setup: bool, heal_available: bool) -> PlayerEvent{
	match (&battle_player.state, get_player_intent_vector(input_state), &input_state.btn_down, &input_state.btn_right){
		(PlayerState::Standing, None, false, false) => (),
		(PlayerState::Standing, Some(x), false, false) => {
			battle_player.facing_vector = x;
			battle_player.snapped_facing_vector = Direction::from_facing_vector(x);
			battle_player.step(battle_player.facing_vector, BattlePlayerContext::running_speed());
			battle_player.state = PlayerState::Running;
		},
		(PlayerState::Standing,_, true, false) =>{
			//if players are standing in a learning zone, switch to learning state
			let player_grid = battle_player.game_coord.to_grid_coord();
			let player_in_plot = ability_plots.iter().find(|plot| plot.pos == player_grid);
			if let Some(_) = player_in_plot {
				battle_player.state = PlayerState::Learning(ActionButton::Primary, 1, learning_timer)
			}else {
				//otherwise, activate the ability assigned to primary
				battle_player.state = activation_state(battle_player.ability_primary, battle_player, button_pos, in_setup, walls, heal_available);
				if matches!(battle_player.state, PlayerState::MeleeAttacking(0, _)){
					return PlayerEvent::MeleeSwing;
				}
			}
		},
		(PlayerState::Standing,_, false, true) =>{
			//if players are standing in a learning zone, switch to learning state
			let player_grid = battle_player.game_coord.to_grid_coord();
			let player_in_plot = ability_plots.iter().find(|plot| plot.pos == player_grid);
			if let Some(_) = player_in_plot {
				battle_player.state = PlayerState::Learning(ActionButton::Secondary, 1, learning_timer)
			}else{
				//otherwise, activate the ability assigned to secondary
				battle_player.state = activation_state(battle_player.ability_secondary, battle_player, button_pos, in_setup, walls, heal_available);
				if matches!(battle_player.state, PlayerState::MeleeAttacking(0, _)){
					return PlayerEvent::MeleeSwing;
				}
			}
		},
		(PlayerState::Standing, _, true, true) => {
			//both action buttons held: ignore until we decide what that should do
		},
		(PlayerState::Running, Some(x), false, false) => {
			//still running
			battle_player.facing_vector = x;
			battle_player.snapped_facing_vector = Direction::from_facing_vector(x);
			battle_player.step(battle_player.facing_vector, BattlePlayerContext::running_speed());
		},
		(PlayerState::Running, _, true, false) =>{
			battle_player.state = PlayerState::Learning(ActionButton::Primary, 1, learning_timer)
		},
		(PlayerState::Running, _, false, true) =>{
			battle_player.state = PlayerState::Learning(ActionButton::Secondary, 1, learning_timer)
		},
		(PlayerState::Running, None, _, _) =>{
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::Running, _, true, true) =>{
			//both action buttons held: stop
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::Learning(_,_,_),_,false,false) =>{
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::Learning(ActionButton::Primary, curr, max), _, true, false) if curr + 1 < *max => {
			//if player is standing in a learning zone
			let player_grid = battle_player.game_coord.to_grid_coord();
			let player_in_plot = ability_plots.iter().find(|plot| plot.pos == player_grid);
			if let Some(_) = player_in_plot {
				battle_player.state = PlayerState::Learning(ActionButton::Primary, curr+1, *max);
			}else{
				battle_player.state = PlayerState::Standing;
			}
		},
		(PlayerState::Learning(ActionButton::Primary, curr, max), _, true, false) if curr + 1 >= *max => {
			let player_grid_square = battle_player.game_coord.to_grid_coord();
			let active_plot = ability_plots.iter()
					.find(|plot| plot.pos == player_grid_square);
			battle_player.state = PlayerState::Standing;
			if let Some(plot) = active_plot {
				//holding on a tile re-learns what's already there: only a new ability makes a sound
				let changed = battle_player.ability_primary != plot.ability;
				battle_player.ability_primary = plot.ability;
				if changed{
					return PlayerEvent::Sound(Sfx::Learn);
				}
			}
		},
		(PlayerState::Learning(ActionButton::Secondary, curr, max), _, false, true) if curr + 1 < *max => {
			let player_grid = battle_player.game_coord.to_grid_coord();
			let player_in_plot = ability_plots.iter().find(|plot| plot.pos == player_grid);
			if let Some(_) = player_in_plot {
				battle_player.state = PlayerState::Learning(ActionButton::Secondary, curr+1, *max);
			}else{
				battle_player.state = PlayerState::Standing;
			}
		}
		(PlayerState::Learning(ActionButton::Secondary, curr, max), _, false, true) if curr + 1 >= *max => {
			let player_grid_square = battle_player.game_coord.to_grid_coord();
			let active_plot = ability_plots.iter()
					.find(|plot| plot.pos == player_grid_square);
			battle_player.state = PlayerState::Standing;
			if let Some(plot) = active_plot {
				let changed = battle_player.ability_secondary != plot.ability;
				battle_player.ability_secondary = plot.ability;
				if changed{
					return PlayerEvent::Sound(Sfx::Learn);
				}
			}
		},
		(PlayerState::Learning(_,_,_), _, _, _) => {
			//switched buttons or pressed both mid-learn: cancel
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::BuildPlacing(_, _), Some(_), _, _) => {
			//moving or turning cancels the build with no partial progress
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::BuildPlacing(curr, max), None, primary, secondary) => {
			//keep holding the same action button that has Build in its slot
			let still_holding = holding_slot_with(battle_player, *primary, *secondary, |ability| matches!(ability, Build));
			if !still_holding{
				battle_player.state = PlayerState::Standing;
			}else if curr + 1 >= *max{
				let sound = build_at(walls, battle_player.build_target());
				battle_player.state = PlayerState::Standing;
				if let Some(sound) = sound{
					return PlayerEvent::Sound(sound);
				}
			}else{
				battle_player.state = PlayerState::BuildPlacing(curr + 1, *max);
			}
		},
		(PlayerState::MeleeAttacking(curr, max), _, _, _) => {
			//recovering from a swing: input is ignored until it finishes
			battle_player.state = if curr + 1 >= *max{
				PlayerState::Standing
			}else{
				PlayerState::MeleeAttacking(curr + 1, *max)
			};
		},
		(PlayerState::RangeTargeting, facing, primary, secondary) =>{
			if holding_slot_with(battle_player, *primary, *secondary, |ability| matches!(ability, RangeAttack)){
				//aiming: the player can still move, at reduced speed, and faces the way they move
				if let Some(angle) = facing{
					battle_player.facing_vector = angle;
					battle_player.snapped_facing_vector = Direction::from_facing_vector(angle);
					battle_player.step(angle, BattlePlayerContext::running_speed() * tuning::AIMING_SPEED_FACTOR);
				}
			}else if !*primary && !*secondary{
				//released: fire, then recover
				battle_player.state = PlayerState::RangeAttacking(0, tuning::seconds(tuning::RANGED_RECOVERY_SECONDS));
				return PlayerEvent::FireArrow;
			}else{
				//pressed the other button, or both: cancel without firing
				battle_player.state = PlayerState::Standing;
			}
		},
		(PlayerState::RangeAttacking(curr, max), _, _, _) =>{
			//recovering from a shot: input is ignored until it finishes
			battle_player.state = if curr + 1 >= *max{
				PlayerState::Standing
			}else{
				PlayerState::RangeAttacking(curr + 1, *max)
			};
		},
		(PlayerState::Healing(_, _), Some(_), _, _) =>{
			//moving cancels the heal with no partial progress
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::Healing(curr, max), None, primary, secondary) =>{
			if !holding_slot_with(battle_player, *primary, *secondary, |ability| matches!(ability, Heal)){
				battle_player.state = PlayerState::Standing;
			}else if curr + 1 >= *max{
				battle_player.state = PlayerState::Standing;
				return PlayerEvent::HealFinished;
			}else{
				battle_player.state = PlayerState::Healing(curr + 1, *max);
			}
		},
		(PlayerState::Repairing(_, _), Some(_), _, _) => {
			//moving or turning cancels the repair with no partial progress
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::Repairing(curr, max), None, primary, secondary) => {
			if !holding_slot_with(battle_player, *primary, *secondary, |ability| matches!(ability, Repair)){
				battle_player.state = PlayerState::Standing;
			}else if curr + 1 >= *max{
				let sound = repair_at(walls, battle_player.build_target());
				battle_player.state = PlayerState::Standing;
				if let Some(sound) = sound{
					return PlayerEvent::Sound(sound);
				}
			}else{
				battle_player.state = PlayerState::Repairing(curr + 1, *max);
			}
		},
		(PlayerState::ButtonPressing(_, _), Some(_), _, _) =>{
			//moving cancels the press with no partial progress
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::ButtonPressing(curr, max), None, primary, secondary) =>{
			//keep holding the same action button that has Press in its slot
			let still_holding = holding_slot_with(battle_player, *primary, *secondary, |ability| matches!(ability, ButtonPress));
			if !still_holding{
				battle_player.state = PlayerState::Standing;
			}else if curr + 1 >= *max{
				battle_player.state = PlayerState::Standing;
				return PlayerEvent::PressedButton;
			}else{
				battle_player.state = PlayerState::ButtonPressing(curr + 1, *max);
			}
		},
		(PlayerState::Dead(ticks_left), _, _, _) =>{
			//input is ignored while dead
			if *ticks_left == 0{
				battle_player.respawn();
			}else{
				battle_player.state = PlayerState::Dead(ticks_left - 1);
			}
		},
		(PlayerState::BuildChoosing, _, _, _) =>{
			battle_player.state = PlayerState::Standing;
			//TODO implement
		},
	}
	PlayerEvent::None
}

/// Something a player did that affects the rest of the battle
#[derive(Clone, Copy, Debug, PartialEq)]
enum PlayerEvent{
	None,
	PressedButton,
	/// Finished a heal bar this tick: heal or plant a ward
	HealFinished,
	/// Released a ranged shot this tick
	FireArrow,
	/// Started a melee swing this tick: damage lands immediately
	MeleeSwing,
	/// Finished something that only needs a sound (a build or a repair)
	Sound(Sfx),
}

/// The state a player enters when using an ability (not learning one).
/// During setup only Press works, and Press only works next to the button.
/// Build won't start on an edge whose wall is already at the top tier, Repair won't start on an empty
/// edge, and Heal won't start if there's nobody to heal and nowhere to put a ward.
fn activation_state(ability: Ability, battle_player: &BattlePlayerContext, button_pos: GridCoord, in_setup: bool, walls: &[WallSegment], heal_available: bool) -> PlayerState{
	if in_setup && !matches!(ability, ButtonPress){
		return PlayerState::Standing;
	}
	match ability {
		Blank => PlayerState::Standing,
		MeleeAttack => PlayerState::MeleeAttacking(0, tuning::seconds(tuning::MELEE_RECOVERY_SECONDS)),
		Armor => PlayerState::Standing,
		RangeAttack => PlayerState::RangeTargeting,
		Vision => PlayerState::Standing,
		//progress bars start at 1: the tick the button is pressed counts, so a bar takes exactly its duration
		Build if can_build(walls, battle_player.build_target()) => PlayerState::BuildPlacing(1, tuning::seconds(tuning::BUILD_SECONDS)),
		Build => PlayerState::Standing,
		Repair if can_repair(walls, battle_player.build_target()) => PlayerState::Repairing(1, tuning::seconds(tuning::REPAIR_SECONDS)),
		Repair => PlayerState::Standing,
		ButtonPress if is_next_to_button(battle_player, button_pos) => PlayerState::ButtonPressing(1, tuning::seconds(tuning::PRESS_SECONDS)),
		ButtonPress => PlayerState::Standing,
		Heal if heal_available => PlayerState::Healing(1, tuning::seconds(tuning::HEAL_SECONDS)),
		Heal => PlayerState::Standing,
	}
}

/// Build can start unless the target edge already has a top-tier wall
fn can_build(walls: &[WallSegment], edge: (GameCoord, GameCoord)) -> bool{
	walls.iter().find(|wall| wall.is_on_edge(edge)).map_or(true, |wall| wall.can_upgrade())
}

/// Finish a build: upgrade the wall on this edge, or place a new tier 1 wall if there isn't one.
/// Returns the sound for what happened, if anything did.
fn build_at(walls: &mut Vec<WallSegment>, edge: (GameCoord, GameCoord)) -> Option<Sfx>{
	match walls.iter_mut().find(|wall| wall.is_on_edge(edge)){
		Some(wall) => wall.upgrade().then_some(Sfx::Upgrade),
		None => {
			walls.push(WallSegment::new(edge));
			Some(Sfx::Build)
		},
	}
}

/// True while the player holds exactly one action button, and that button's slot has an
/// ability matching `is_ability`. Used to keep hold-to-fill bars (Press, Build, Repair) going.
fn holding_slot_with(battle_player: &BattlePlayerContext, primary: bool, secondary: bool, is_ability: impl Fn(Ability) -> bool) -> bool{
	(primary && !secondary && is_ability(battle_player.ability_primary))
		|| (secondary && !primary && is_ability(battle_player.ability_secondary))
}

/// Repair can start only if there's a wall, window or door on the target edge
fn can_repair(walls: &[WallSegment], edge: (GameCoord, GameCoord)) -> bool{
	walls.iter().any(|wall| wall.is_on_edge(edge))
}

/// Finish a repair on whatever is on this edge (see WallSegment::repair). Returns the sound for
/// what happened: patching damage, or turning it into a window or a door.
fn repair_at(walls: &mut Vec<WallSegment>, edge: (GameCoord, GameCoord)) -> Option<Sfx>{
	let wall = walls.iter_mut().find(|wall| wall.is_on_edge(edge))?;
	let was_damaged = wall.is_damaged();
	wall.repair();
	Some(match wall.variant{
		_ if was_damaged => Sfx::Repair,
		WallVariant::Window => Sfx::Window,
		WallVariant::Door => Sfx::Door,
		WallVariant::Wall => Sfx::Repair,
	})
}

/// On the button's tile or one of the 8 around it
fn is_next_to_button(battle_player: &BattlePlayerContext, button_pos: GridCoord) -> bool{
	let tile = battle_player.game_coord.to_grid_coord();
	(tile.x - button_pos.x).abs() <= 1 && (tile.y - button_pos.y).abs() <= 1
}

#[cfg(test)]
mod join_tests {
	use super::*;
	use crate::game_context::Player;

	const PAD_A: DeviceId = DeviceId::Gamepad(7);
	const PAD_B: DeviceId = DeviceId::Gamepad(8);

	fn hold_start(battle: &mut BattleContext, input: &mut InputManager, device: DeviceId, ticks: u32){
		input.input_for_test(device).btn_start = true;
		for _ in 0..ticks{
			battle.update_joins(input);
		}
	}

	fn release_start(battle: &mut BattleContext, input: &mut InputManager, device: DeviceId){
		input.input_for_test(device).btn_start = false;
		battle.update_joins(input);
	}

	fn devices(battle: &BattleContext) -> Vec<DeviceId>{
		battle.players.iter().map(|p| p.device).collect()
	}

	#[test]
	fn title_device_still_holding_start_does_not_leave(){
		let mut input = InputManager::new();
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		hold_start(&mut battle, &mut input, DeviceId::Keyboard, TICK_RATE * 3);
		assert_eq!(devices(&battle), vec![DeviceId::Keyboard]);
	}

	#[test]
	fn holding_start_for_a_second_joins_and_a_tap_does_not(){
		let mut input = InputManager::new();
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		hold_start(&mut battle, &mut input, PAD_A, TICK_RATE - 1);
		release_start(&mut battle, &mut input, PAD_A);
		assert_eq!(battle.players.len(), 1, "a short hold must not join");
		hold_start(&mut battle, &mut input, PAD_A, TICK_RATE);
		assert_eq!(devices(&battle), vec![DeviceId::Keyboard, PAD_A]);
		assert_eq!(battle.players[1].slot, 1);
	}

	#[test]
	fn joining_requires_release_before_leaving(){
		let mut input = InputManager::new();
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		hold_start(&mut battle, &mut input, PAD_A, TICK_RATE);
		assert_eq!(battle.players.len(), 2);
		for _ in 0..TICK_RATE * 2{
			hold_start(&mut battle, &mut input, PAD_A, 1);
			assert_eq!(battle.players.len(), 2, "one long hold joins once and does not then leave");
		}
		release_start(&mut battle, &mut input, PAD_A);
		hold_start(&mut battle, &mut input, PAD_A, TICK_RATE);
		assert_eq!(devices(&battle), vec![DeviceId::Keyboard]);
	}

	#[test]
	fn freed_slot_is_reused_and_player_count_is_capped(){
		let mut input = InputManager::new();
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		for id in 1..=5{
			hold_start(&mut battle, &mut input, DeviceId::Gamepad(id), TICK_RATE);
		}
		assert_eq!(battle.players.len(), MAX_PLAYERS);
		//slot 1's player leaves, then the waiting fifth pad joins into slot 1
		release_start(&mut battle, &mut input, DeviceId::Gamepad(1));
		hold_start(&mut battle, &mut input, DeviceId::Gamepad(1), TICK_RATE);
		release_start(&mut battle, &mut input, DeviceId::Gamepad(5));
		hold_start(&mut battle, &mut input, DeviceId::Gamepad(5), TICK_RATE);
		let joined = battle.players.iter().find(|p| p.device == DeviceId::Gamepad(5)).unwrap();
		assert_eq!(joined.slot, 1);
	}

	#[test]
	fn disconnect_during_setup_removes_the_player(){
		let mut input = InputManager::new();
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		hold_start(&mut battle, &mut input, PAD_B, TICK_RATE);
		assert_eq!(battle.players.len(), 2);
		input.disconnect_for_test(PAD_B);
		battle.update_joins(&input);
		assert_eq!(devices(&battle), vec![DeviceId::Keyboard]);
	}

	#[test]
	fn everyone_leaving_returns_to_the_title_screen(){
		let mut input = InputManager::new();
		let mut sound = SoundManager::new();
		let mut game = GameObject{
			phase: GameContext::Battle(BattleContext::new(PAD_A)),
			player: Some(Player{device: PAD_A}),
			debug: DebugSettings::default(),
		};
		//skip the Starting state, which starts the music
		if let GameContext::Battle(battle) = &mut game.phase{
			battle.state = BattleState::Live;
		}
		input.input_for_test(PAD_A).btn_start = false;
		BattleContext::handle_tick(&mut game, &input, &mut sound);
		input.input_for_test(PAD_A).btn_start = true;
		for _ in 0..TICK_RATE{
			BattleContext::handle_tick(&mut game, &input, &mut sound);
		}
		assert!(matches!(game.phase, GameContext::StartScreen(_)));
		assert!(game.player.is_none());
	}

	#[test]
	fn camera_zooms_out_to_fit_spread_out_players(){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		let mut far = BattlePlayerContext::new(PAD_A, 1);
		far.game_coord = GameCoord{x: 2000, y: 0};
		battle.players.push(far);
		for _ in 0..200{
			battle.camera_state.follow_players(&battle.players, &battle.wards, battle.button.pos.center());
		}
		assert!(battle.camera_state.scale < 0.6, "scale was {}", battle.camera_state.scale);
		assert_eq!(battle.camera_state.pos, battle.button.pos.center(), "camera stays centred on the button");
	}
}

#[cfg(test)]
mod round_tests {
	use super::*;
	use crate::game_context::Player;

	const PAD: DeviceId = DeviceId::Gamepad(3);

	/// A battle already past its first tick (so no music), with the keyboard player holding Press in primary
	fn new_game() -> (GameObject, InputManager, SoundManager){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.state = BattleState::Live;
		battle.rng = Rng::new(99);
		battle.players[0].ability_primary = ButtonPress;
		let game = GameObject{ phase: GameContext::Battle(battle), player: Some(Player{device: DeviceId::Keyboard}), debug: DebugSettings::default() };
		(game, InputManager::new(), SoundManager::new())
	}

	fn battle(game: &mut GameObject) -> &mut BattleContext{
		let GameContext::Battle(battle) = &mut game.phase else { panic!("not in battle") };
		battle
	}

	fn tick(game: &mut GameObject, input: &InputManager, sound: &mut SoundManager, times: u32){
		for _ in 0..times{
			BattleContext::handle_tick(game, input, sound);
		}
	}

	fn press_ticks() -> u32{
		tuning::seconds(tuning::PRESS_SECONDS)
	}

	#[test]
	fn holding_press_next_to_the_button_starts_the_round_and_closes_joining(){
		let (mut game, mut input, mut sound) = new_game();
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, press_ticks() - 1);
		assert!(battle(&mut game).in_setup(), "the press bar hasn't filled yet");
		tick(&mut game, &input, &mut sound, 1);
		assert!(!battle(&mut game).in_setup(), "a full press starts the round");
		assert!(matches!(battle(&mut game).button.state, ButtonState::Inactive{..}));

		input.input_for_test(PAD).btn_start = true;
		tick(&mut game, &input, &mut sound, TICK_RATE * 2);
		assert_eq!(battle(&mut game).players.len(), 1, "no joining once the round has started");
	}

	#[test]
	fn press_needs_to_be_next_to_the_button(){
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).players[0].game_coord = GridCoord{x: 3, y: 3}.center();
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, press_ticks() * 2);
		assert!(battle(&mut game).in_setup());
	}

	#[test]
	fn moving_or_releasing_cancels_the_press(){
		let (mut game, mut input, mut sound) = new_game();
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, press_ticks() - 3);
		input.input_for_test(DeviceId::Keyboard).dpad_left = true;
		tick(&mut game, &input, &mut sound, 1);
		input.input_for_test(DeviceId::Keyboard).dpad_left = false;
		assert!(matches!(battle(&mut game).players[0].state, PlayerState::Standing));
		//starting again needs a full bar, not just the last few ticks
		tick(&mut game, &input, &mut sound, 5);
		assert!(battle(&mut game).in_setup());

		input.input_for_test(DeviceId::Keyboard).btn_down = false;
		tick(&mut game, &input, &mut sound, 1);
		assert!(matches!(battle(&mut game).players[0].state, PlayerState::Standing));
	}

	#[test]
	fn other_abilities_do_nothing_during_setup(){
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).players[0].ability_primary = Build;
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, 60);
		assert!(battle(&mut game).walls.is_empty());
		assert!(matches!(battle(&mut game).players[0].state, PlayerState::Standing));
	}

	#[test]
	fn losing_clears_the_field_and_returns_to_setup(){
		let (mut game, mut input, mut sound) = new_game();
		input.input_for_test(PAD).btn_start = true;
		tick(&mut game, &input, &mut sound, TICK_RATE);
		input.input_for_test(PAD).btn_start = false;
		assert_eq!(battle(&mut game).players.len(), 2);

		{
			let battle = battle(&mut game);
			battle.button.state = ButtonState::Active{ticks_left: 0};
			battle.survival_ticks = 500;
			battle.walls.push(WallSegment::new((GridCoord{x: 4, y: 4}.top_left(), GridCoord{x: 4, y: 4}.top_right())));
			battle.players[1].game_coord = GridCoord{x: 9, y: -6}.center();
			battle.players[1].ability_primary = Build;
		}
		tick(&mut game, &input, &mut sound, 1);

		let battle = battle(&mut game);
		assert!(battle.in_setup());
		assert_eq!(battle.last_survival_ticks, Some(501));
		assert_eq!(battle.survival_ticks, 0);
		assert!(battle.walls.is_empty());
		assert!(battle.enemies.is_empty());
		assert_eq!(battle.players.len(), 2, "players stay joined");
		assert_eq!(battle.players[1].game_coord, BattlePlayerContext::spawn_point(1));
		assert!(matches!(battle.players[1].ability_primary, Build), "abilities are kept");
	}

	#[test]
	fn active_button_pressed_in_time_survives(){
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).button.state = ButtonState::Active{ticks_left: press_ticks() + 5};
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, press_ticks() + 1);
		assert!(matches!(battle(&mut game).button.state, ButtonState::Inactive{..}));
		assert!(battle(&mut game).last_survival_ticks.is_none());
	}
}

#[cfg(test)]
mod zombie_tests {
	use super::*;
	use crate::battle_objects::buildables::WallVariant;
	use crate::game_context::Player;

	/// A round in progress with one keyboard player at their spawn tile and no zombies
	fn round_in_progress() -> BattleContext{
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.state = BattleState::Live;
		battle.rng = Rng::new(7);
		battle.button.state = ButtonState::Inactive{ticks_left: 100_000};
		battle
	}

	fn distance_from_button_tiles(battle: &BattleContext, enemy: &Enemy) -> f32{
		enemy.pos.pythagorean_distance_to(&battle.button.pos.center()) / GridCoord::grid_size() as f32
	}

	#[test]
	fn no_zombies_spawn_during_setup(){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.state = BattleState::Live;
		let mut game = GameObject{ phase: GameContext::Battle(battle), player: Some(Player{device: DeviceId::Keyboard}), debug: DebugSettings::default() };
		let input = InputManager::new();
		let mut sound = SoundManager::new();
		for _ in 0..TICK_RATE * 20{
			BattleContext::handle_tick(&mut game, &input, &mut sound);
		}
		let GameContext::Battle(battle) = &game.phase else { panic!() };
		assert!(battle.enemies.is_empty());
	}

	/// Start a wave right now
	fn wave_due(mut battle: BattleContext) -> BattleContext{
		battle.next_wave_ticks = 0;
		battle
	}

	#[test]
	fn clusters_spawn_on_the_ring_8_tiles_out_with_no_walls(){
		let mut battle = wave_due(round_in_progress());
		battle.spawn_zombies(0.0);
		let (min, max) = tuning::SPAWN_CLUSTER_SIZE;
		assert!(battle.enemies.len() as u32 >= min && battle.enemies.len() as u32 <= max);
		for enemy in &battle.enemies{
			let d = distance_from_button_tiles(&battle, enemy);
			assert!(d > 6.0 && d < 10.0, "spawned {} tiles out", d);
		}
	}

	#[test]
	fn ring_moves_out_past_the_furthest_wall(){
		let mut battle = wave_due(round_in_progress());
		let far_tile = GridCoord{x: 6, y: 0};
		battle.walls.push(WallSegment::new((far_tile.top_right(), far_tile.bottom_right())));
		let radius = battle.spawn_ring_radius_tiles();
		assert!(radius > 14.0 && radius < 15.0, "radius was {}", radius);
		battle.spawn_zombies(0.0);
		assert!(!battle.enemies.is_empty());
		for enemy in &battle.enemies{
			let d = distance_from_button_tiles(&battle, enemy);
			assert!(d > radius - 2.0 && d < radius + 2.0, "spawned {} tiles out, ring {}", d, radius);
		}
	}

	/// Run the spawner for `seconds` at a fixed difficulty, recording each tick's zombie count
	fn run_spawner(battle: &mut BattleContext, difficulty: f32, seconds: u32) -> Vec<usize>{
		(0..TICK_RATE * seconds).map(|_| { battle.spawn_zombies(difficulty); battle.enemies.len() }).collect()
	}

	#[test]
	fn the_first_wave_waits_for_the_builders_head_start(){
		let mut battle = round_in_progress();
		let counts = run_spawner(&mut battle, 0.0, tuning::FIRST_WAVE_SECONDS as u32 + 10);
		let first_spawn = counts.iter().position(|&n| n > 0).expect("the first wave came");
		assert_eq!(first_spawn as u32, tuning::seconds(tuning::FIRST_WAVE_SECONDS));
		assert_eq!(battle.wave_number, 1);
		assert_eq!(battle.wave_remaining, 0, "the whole wave is out within 10 seconds");
		assert_eq!(battle.enemies.len() as u32, tuning::wave_size(0.0, 1));
	}

	#[test]
	fn waves_scale_linearly_with_joined_players(){
		assert_eq!(tuning::wave_size(0.0, 3), 3 * tuning::wave_size(0.0, 1));
		assert_eq!(tuning::wave_size(1.0, 4), 4 * tuning::wave_size(1.0, 1));
		assert!(tuning::wave_size(1.0, 1) > tuning::wave_size(0.0, 1), "waves grow with difficulty");

		let mut battle = wave_due(round_in_progress());
		for slot in 1..3{
			battle.players.push(BattlePlayerContext::new(DeviceId::Gamepad(slot as u32), slot));
		}
		run_spawner(&mut battle, 0.0, 10);
		assert_eq!(battle.enemies.len() as u32, tuning::wave_size(0.0, 3));
	}

	#[test]
	fn waves_come_on_schedule_with_quiet_breaks_between_even_if_zombies_are_left(){
		let mut battle = wave_due(round_in_progress());
		let mut starts = Vec::new();
		let mut counts = Vec::new();
		for tick in 0..TICK_RATE * 200{
			let wave_before = battle.wave_number;
			battle.spawn_zombies(0.0);
			if battle.wave_number > wave_before{
				starts.push(tick as usize);
			}
			counts.push(battle.enemies.len());
		}
		//nobody kills anything, yet the waves keep coming
		assert!(starts.len() >= 3, "three waves in 200 s, leftovers or not: {:?}", starts);
		assert_eq!(*counts.last().unwrap() as u32, starts.len() as u32 * tuning::wave_size(0.0, 1));
		let (min, max) = tuning::wave_interval_range_ticks(0.0);
		for pair in starts.windows(2){
			let gap = (pair[1] - pair[0]) as u32;
			assert!(gap >= min && gap <= max + 1, "waves {} ticks apart, expected {}..={}", gap, min, max);
		}
		//a wave is all out within 10 seconds, then nothing spawns until the next
		let quiet = &counts[starts[0] + tuning::seconds(10.0) as usize..starts[1]];
		assert!(quiet.windows(2).all(|w| w[0] == w[1]), "a break between waves");
	}

	#[test]
	fn the_wave_schedule_varies(){
		let gaps: HashSet<u32> = (0..20).map(|seed| {
			let mut battle = wave_due(round_in_progress());
			battle.rng = Rng::new(seed + 1);
			battle.spawn_zombies(0.0);
			battle.next_wave_ticks
		}).collect();
		assert!(gaps.len() > 5, "random delay added to the schedule: {:?}", gaps);
	}

	#[test]
	fn the_field_never_passes_its_cap(){
		let mut battle = round_in_progress();
		battle.wave_remaining = 1_000;
		battle.next_wave_ticks = 1_000_000;
		let counts = run_spawner(&mut battle, 1.0, 300);
		assert_eq!(*counts.iter().max().unwrap(), tuning::max_zombies(1));
		battle.enemies.truncate(10);
		run_spawner(&mut battle, 1.0, 30);
		assert_eq!(battle.enemies.len(), tuning::max_zombies(1), "the rest of the wave comes out as zombies die");
	}

	#[test]
	fn the_hud_counts_down_to_the_next_wave(){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		assert_eq!(wave_status(&battle), None, "nothing in setup");
		battle.button.state = ButtonState::Inactive{ticks_left: 100_000};
		battle.next_wave_ticks = tuning::seconds(12.0);
		assert_eq!(wave_status(&battle), Some(("Wave 1 in 0:12".to_string(), false)));
		battle.wave_number = 1;
		battle.wave_remaining = 3;
		assert_eq!(wave_status(&battle), Some(("Wave 1 incoming!".to_string(), true)));
	}

	#[test]
	fn a_loss_resets_the_wave_schedule(){
		let mut battle = wave_due(round_in_progress());
		run_spawner(&mut battle, 0.0, 5);
		battle.reset_after_loss();
		assert_eq!((battle.wave_number, battle.wave_remaining), (0, 0));
		assert_eq!(battle.next_wave_ticks, tuning::seconds(tuning::FIRST_WAVE_SECONDS));
	}

	#[test]
	fn touching_zombie_hits_once_per_second_and_armor_halves_it(){
		let mut battle = round_in_progress();
		battle.enemies.push(Enemy::new(battle.players[0].game_coord));
		battle.zombie_attacks(false);
		assert_eq!(battle.players[0].health.0, 100 - Enemy::attack_power());
		for _ in 0..tuning::seconds(tuning::ZOMBIE_ATTACK_SECONDS) - 1{
			battle.zombie_attacks(false);
		}
		assert_eq!(battle.players[0].health.0, 100 - Enemy::attack_power(), "still cooling down");
		battle.zombie_attacks(false);
		assert_eq!(battle.players[0].health.0, 100 - 2 * Enemy::attack_power());

		let mut armored = round_in_progress();
		armored.players[0].ability_secondary = Armor;
		armored.enemies.push(Enemy::new(armored.players[0].game_coord));
		armored.zombie_attacks(false);
		assert_eq!(armored.players[0].health.0, 100 - Enemy::attack_power() / 2);
	}

	#[test]
	fn distant_zombie_does_not_hit(){
		let mut battle = round_in_progress();
		let pos = battle.players[0].game_coord;
		battle.enemies.push(Enemy::new(GameCoord{x: pos.x + 2 * GridCoord::grid_size(), y: pos.y}));
		battle.zombie_attacks(false);
		assert_eq!(battle.players[0].health.0, 100);
	}

	#[test]
	fn dead_players_respawn_after_30_seconds_with_abilities_and_are_not_hit(){
		let mut battle = round_in_progress();
		battle.players[0].ability_primary = Build;
		battle.players[0].game_coord = GridCoord{x: 5, y: 5}.center();
		battle.players[0].health.0 = 5;
		battle.enemies.push(Enemy::new(battle.players[0].game_coord));
		battle.zombie_attacks(false);
		assert!(!battle.players[0].is_alive());
		assert!(!battle.get_visible_squares().contains(&GridCoord{x: 5, y: 5}), "dead players don't see");
		//keep zombies away from the spawn tile: with nobody alive they'd head for the button,
		//right next to it, and hit the player the moment they respawn
		battle.enemies[0].behavior = EnemyBehavior::Waiting(1_000_000);
		battle.spawn_cooldown = 1_000_000;

		let mut game = GameObject{ phase: GameContext::Battle(battle), player: Some(Player{device: DeviceId::Keyboard}), debug: DebugSettings::default() };
		let input = InputManager::new();
		let mut sound = SoundManager::new();
		for _ in 0..tuning::seconds(tuning::RESPAWN_SECONDS){
			BattleContext::handle_tick(&mut game, &input, &mut sound);
			let GameContext::Battle(battle) = &game.phase else { panic!() };
			assert!(!battle.players[0].is_alive(), "respawned early");
			assert_eq!(battle.players[0].health.0, 0, "dead players can't be hit");
		}
		BattleContext::handle_tick(&mut game, &input, &mut sound);
		let GameContext::Battle(battle) = &game.phase else { panic!() };
		let player = &battle.players[0];
		assert!(player.is_alive());
		assert_eq!(player.health.0, tuning::PLAYER_MAX_HEALTH);
		assert_eq!(player.game_coord, BattlePlayerContext::spawn_point(0));
		assert!(matches!(player.ability_primary, Build));
	}

	#[test]
	fn zombie_at_a_wall_chews_through_it(){
		let mut battle = round_in_progress();
		let tile = GridCoord{x: 4, y: 4};
		battle.walls.push(WallSegment::new((tile.top_left(), tile.top_right())));
		let mut zombie = Enemy::new(tile.center());
		zombie.behavior = EnemyBehavior::AttackWalls(0, 150, Vec::new());
		battle.enemies.push(zombie);

		let hits_needed = (100 + Enemy::attack_power() - 1) / Enemy::attack_power();
		let ticks_needed = (hits_needed - 1) * tuning::seconds(tuning::ZOMBIE_ATTACK_SECONDS) + 1;
		for _ in 0..ticks_needed - 1{
			battle.zombie_attacks(false);
		}
		assert_eq!(battle.walls.len(), 1, "wall should survive until the last hit");
		battle.zombie_attacks(false);
		assert!(battle.walls.is_empty());
	}

	#[test]
	fn passing_zombie_does_not_damage_walls(){
		let mut battle = round_in_progress();
		let tile = GridCoord{x: 4, y: 4};
		battle.walls.push(WallSegment::new((tile.top_left(), tile.top_right())));
		battle.walls[0].variant = WallVariant::Window;
		battle.enemies.push(Enemy::new(tile.center()));
		for _ in 0..TICK_RATE * 5{
			battle.zombie_attacks(false);
		}
		assert_eq!(battle.walls[0].health.0, 100);
	}

	#[test]
	fn camera_ignores_dead_players(){
		let mut battle = round_in_progress();
		let mut far = BattlePlayerContext::new(DeviceId::Gamepad(1), 1);
		far.game_coord = GameCoord{x: 3000, y: 0};
		far.state = PlayerState::Dead(100);
		battle.players.push(far);
		for _ in 0..200{
			battle.camera_state.follow_players(&battle.players, &battle.wards, battle.button.pos.center());
		}
		assert_eq!(battle.camera_state.pos, battle.button.pos.center());
		assert!(battle.camera_state.scale > 1.0, "a dead player far away shouldn't zoom the camera out (scale {})", battle.camera_state.scale);
	}

	#[test]
	fn zombie_near_a_player_keeps_chasing_and_closes_in(){
		let mut battle = round_in_progress();
		let player_pos = GridCoord{x: 10, y: 0}.center();
		battle.players[0].game_coord = player_pos;
		battle.enemies.push(Enemy::new(GridCoord{x: 14, y: 0}.center()));
		let start_distance = battle.enemies[0].pos.pythagorean_distance_to(&player_pos);
		let mut game = GameObject{ phase: GameContext::Battle(battle), player: Some(Player{device: DeviceId::Keyboard}), debug: DebugSettings::default() };
		let input = InputManager::new();
		let mut sound = SoundManager::new();
		for _ in 0..20{
			BattleContext::handle_tick(&mut game, &input, &mut sound);
		}
		let GameContext::Battle(battle) = &game.phase else { panic!() };
		let zombie = &battle.enemies[0];
		assert!(matches!(zombie.behavior, EnemyBehavior::TargetPlayer(..)), "zombie stopped chasing");
		assert!(zombie.pos.pythagorean_distance_to(&player_pos) < start_distance - 10.0);
	}

	/// Wall in the tile the player stands on, on all four sides
	fn box_in_player(battle: &mut BattleContext, tile: GridCoord){
		battle.walls.push(WallSegment::new((tile.top_left(), tile.top_right())));
		battle.walls.push(WallSegment::new((tile.top_right(), tile.bottom_right())));
		battle.walls.push(WallSegment::new((tile.bottom_left(), tile.bottom_right())));
		battle.walls.push(WallSegment::new((tile.top_left(), tile.bottom_left())));
	}

	#[test]
	fn walled_in_player_cannot_be_hit_through_a_corner(){
		let mut battle = round_in_progress();
		let tile = GridCoord{x: 5, y: 5};
		box_in_player(&mut battle, tile);
		//player tucked into the top-right corner of their tile, zombie tucked against the same
		//corner from the diagonal tile outside: centres ~8.5 units apart, well within reach
		let corner = tile.top_right();
		battle.players[0].game_coord = GameCoord{x: corner.x - 3, y: corner.y + 3};
		battle.enemies.push(Enemy::new(GameCoord{x: corner.x + 3, y: corner.y - 3}));
		for _ in 0..TICK_RATE * 5{
			battle.zombie_attacks(false);
		}
		assert_eq!(battle.players[0].health.0, 100);
	}

	#[test]
	fn walled_in_player_cannot_be_hit_through_a_wall(){
		let mut battle = round_in_progress();
		let tile = GridCoord{x: 5, y: 5};
		box_in_player(&mut battle, tile);
		let edge_x = tile.top_right().x;
		battle.players[0].game_coord = GameCoord{x: edge_x - 3, y: tile.center().y};
		battle.enemies.push(Enemy::new(GameCoord{x: edge_x + 3, y: tile.center().y}));
		for _ in 0..TICK_RATE * 5{
			battle.zombie_attacks(false);
		}
		assert_eq!(battle.players[0].health.0, 100);
	}

	#[test]
	fn a_wall_elsewhere_does_not_stop_an_attack(){
		let mut battle = round_in_progress();
		box_in_player(&mut battle, GridCoord{x: 20, y: 20});
		battle.enemies.push(Enemy::new(battle.players[0].game_coord));
		battle.zombie_attacks(false);
		assert_eq!(battle.players[0].health.0, 100 - Enemy::attack_power());
	}
}

#[cfg(test)]
mod melee_tests {
	use super::*;
	use crate::game_context::Player;

	/// A round in progress: keyboard player at tile (10, 0) facing east with Melee in primary
	fn new_game() -> (GameObject, InputManager, SoundManager){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.state = BattleState::Live;
		battle.rng = Rng::new(3);
		battle.button.state = ButtonState::Inactive{ticks_left: 100_000};
		//keep spawning out of the way
		battle.spawn_cooldown = 100_000;
		battle.players[0].game_coord = GridCoord{x: 10, y: 0}.center();
		battle.players[0].ability_primary = MeleeAttack;
		let game = GameObject{ phase: GameContext::Battle(battle), player: Some(Player{device: DeviceId::Keyboard}), debug: DebugSettings::default() };
		(game, InputManager::new(), SoundManager::new())
	}

	fn battle(game: &mut GameObject) -> &mut BattleContext{
		let GameContext::Battle(battle) = &mut game.phase else { panic!("not in battle") };
		battle
	}

	/// Put a zombie on a tile, parked so it doesn't wander during the test
	fn zombie_at(game: &mut GameObject, tile: GridCoord){
		let mut zombie = Enemy::new(tile.center());
		zombie.behavior = EnemyBehavior::AttackWalls(0, 1_000_000, Vec::new());
		zombie.attack_cooldown = 1_000_000;
		battle(game).enemies.push(zombie);
	}

	fn healths(game: &mut GameObject) -> Vec<u32>{
		battle(game).enemies.iter().map(|enemy| enemy.health.0).collect()
	}

	fn swing(game: &mut GameObject, input: &mut InputManager, sound: &mut SoundManager){
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		BattleContext::handle_tick(game, input, sound);
		input.input_for_test(DeviceId::Keyboard).btn_down = false;
		BattleContext::handle_tick(game, input, sound);
	}

	#[test]
	fn swing_hits_the_three_tiles_in_front_and_the_players_own_tile(){
		let (mut game, mut input, mut sound) = new_game();
		for tile in [GridCoord{x: 11, y: 0}, GridCoord{x: 11, y: -1}, GridCoord{x: 11, y: 1}, GridCoord{x: 10, y: 0}]{
			zombie_at(&mut game, tile);
		}
		//behind, beside and two tiles ahead: all out of the swing
		for tile in [GridCoord{x: 9, y: 0}, GridCoord{x: 10, y: 1}, GridCoord{x: 12, y: 0}]{
			zombie_at(&mut game, tile);
		}
		swing(&mut game, &mut input, &mut sound);
		let hit = 100 - tuning::MELEE_DAMAGE;
		assert_eq!(healths(&mut game), vec![hit, hit, hit, hit, 100, 100, 100]);
	}

	#[test]
	fn two_hits_kill_and_dead_zombies_are_removed(){
		let (mut game, mut input, mut sound) = new_game();
		zombie_at(&mut game, GridCoord{x: 11, y: 0});
		swing(&mut game, &mut input, &mut sound);
		BattleContext::handle_tick(&mut game, &input, &mut sound);
		for _ in 0..tuning::seconds(tuning::MELEE_RECOVERY_SECONDS){
			BattleContext::handle_tick(&mut game, &input, &mut sound);
		}
		swing(&mut game, &mut input, &mut sound);
		assert!(battle(&mut game).enemies.is_empty());
	}

	#[test]
	fn holding_the_button_cannot_swing_faster_than_the_recovery(){
		let (mut game, mut input, mut sound) = new_game();
		zombie_at(&mut game, GridCoord{x: 11, y: 0});
		battle(&mut game).enemies[0].health = (1000, 1000);
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		let ticks = tuning::seconds(tuning::MELEE_RECOVERY_SECONDS) * 4;
		for _ in 0..ticks{
			BattleContext::handle_tick(&mut game, &input, &mut sound);
		}
		let swings = (1000 - battle(&mut game).enemies[0].health.0) / tuning::MELEE_DAMAGE;
		assert!(swings >= 3 && swings <= 4, "{} swings in {} ticks", swings, ticks);
	}

	#[test]
	fn player_cannot_move_while_recovering(){
		let (mut game, mut input, mut sound) = new_game();
		swing(&mut game, &mut input, &mut sound);
		let before = battle(&mut game).players[0].game_coord;
		input.input_for_test(DeviceId::Keyboard).dpad_right = true;
		for _ in 0..tuning::seconds(tuning::MELEE_RECOVERY_SECONDS) - 3{
			BattleContext::handle_tick(&mut game, &input, &mut sound);
		}
		assert_eq!(battle(&mut game).players[0].game_coord, before);
	}

	#[test]
	fn walls_block_melee(){
		let (mut game, mut input, mut sound) = new_game();
		let tile = GridCoord{x: 10, y: 0};
		battle(&mut game).walls.push(WallSegment::new((tile.top_right(), tile.bottom_right())));
		zombie_at(&mut game, GridCoord{x: 11, y: 0});
		swing(&mut game, &mut input, &mut sound);
		assert_eq!(healths(&mut game), vec![100]);
	}

	#[test]
	fn melee_does_nothing_during_setup(){
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).button.state = ButtonState::NeverPressed;
		zombie_at(&mut game, GridCoord{x: 11, y: 0});
		swing(&mut game, &mut input, &mut sound);
		assert_eq!(healths(&mut game), vec![100]);
	}

	#[test]
	fn zombie_partly_inside_a_swing_tile_is_hit(){
		let (mut game, mut input, mut sound) = new_game();
		//centre is 4 units past the far edge of the tile in front, so most of the body is still inside it
		let front = GridCoord{x: 11, y: 0};
		let edge = front.center().x + GridCoord::grid_size() / 2;
		let mut zombie = Enemy::new(GameCoord{x: edge + 4, y: front.center().y});
		zombie.behavior = EnemyBehavior::AttackWalls(0, 1_000_000, Vec::new());
		zombie.attack_cooldown = 1_000_000;
		assert_eq!(zombie.pos.to_grid_coord(), GridCoord{x: 12, y: 0}, "centre should be outside the swing");
		battle(&mut game).enemies.push(zombie);
		swing(&mut game, &mut input, &mut sound);
		assert_eq!(healths(&mut game), vec![100 - tuning::MELEE_DAMAGE]);
	}

	#[test]
	fn zombie_just_clear_of_the_swing_is_not_hit(){
		let (mut game, mut input, mut sound) = new_game();
		//body's near edge exactly on the far edge of the front tile: touching, not overlapping
		let front = GridCoord{x: 11, y: 0};
		let edge = front.center().x + GridCoord::grid_size() / 2;
		let mut zombie = Enemy::new(GameCoord{x: edge + Enemy::width() as i32 / 2, y: front.center().y});
		zombie.behavior = EnemyBehavior::AttackWalls(0, 1_000_000, Vec::new());
		zombie.attack_cooldown = 1_000_000;
		battle(&mut game).enemies.push(zombie);
		swing(&mut game, &mut input, &mut sound);
		assert_eq!(healths(&mut game), vec![100]);
	}
}

#[cfg(test)]
mod fog_tests {
	use super::*;

	#[test]
	fn only_zombies_on_visible_tiles_are_drawn_unless_fog_is_off(){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		//player 0 spawns at (0, -1) facing east
		battle.enemies.push(Enemy::new(GridCoord{x: 2, y: -1}.center())); //in the sight cone
		battle.enemies.push(Enemy::new(GridCoord{x: -6, y: -1}.center())); //behind, out of sight
		let visible = battle.get_visible_squares();
		assert!(visible.contains(&GridCoord{x: 2, y: -1}));
		assert!(!visible.contains(&GridCoord{x: -6, y: -1}));

		let drawn = visible_enemies(&battle, &visible, true);
		assert_eq!(drawn.len(), 1);
		assert_eq!(drawn[0].pos, GridCoord{x: 2, y: -1}.center());
		assert_eq!(visible_enemies(&battle, &visible, false).len(), 2, "fog off draws everything");
	}

	#[test]
	fn only_the_home_area_is_visible_while_everyone_is_dead(){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.enemies.push(Enemy::new(GridCoord{x: 4, y: -1}.center()));
		battle.players[0].state = PlayerState::Dead(100);
		let visible = battle.get_visible_squares();
		let home: HashSet<GridCoord> = battle.home_squares().into_iter().collect();
		assert_eq!(visible, home);
		assert!(visible_enemies(&battle, &visible, true).is_empty(), "zombies outside the home area stay hidden");
	}

	#[test]
	fn the_home_area_covers_the_button_ability_tiles_and_their_neighbours_but_not_the_corners(){
		let battle = BattleContext::new(DeviceId::Keyboard);
		let home = battle.home_squares();
		for plot in &battle.ability_plots{
			for dx in -1..=1{
				for dy in -1..=1{
					let tile = plot.pos.offset((dx, dy));
					assert!(home.contains(&tile), "{:?}, next to {:?}, isn't in the home area", tile, plot.pos);
				}
			}
		}
		assert!(home.contains(&battle.button.pos));
		assert_eq!(home.len(), 45, "a 7x7 block without its 4 corners");
		assert!(!home.contains(&battle.button.pos.offset((3, 3))));
		assert!(!home.contains(&battle.button.pos.offset((4, 0))));
	}

	#[test]
	fn zombies_by_the_button_are_seen_even_with_everyone_dead_and_walls_in_the_way(){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.players[0].state = PlayerState::Dead(100);
		//box the zombie's tile in on every side
		let tile = GridCoord{x: 1, y: 1};
		for edge in [(tile.top_left(), tile.top_right()), (tile.top_right(), tile.bottom_right()), (tile.bottom_left(), tile.bottom_right()), (tile.top_left(), tile.bottom_left())]{
			battle.walls.push(WallSegment::new(edge));
		}
		battle.enemies.push(Enemy::new(GridCoord{x: 1, y: 1}.center()));
		let visible = battle.get_visible_squares();
		assert_eq!(visible_enemies(&battle, &visible, true).len(), 1);
	}
}

#[cfg(test)]
mod god_mode_tests {
	use super::*;
	use crate::game_context::Player;

	fn round_in_progress() -> BattleContext{
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.state = BattleState::Live;
		battle.button.state = ButtonState::Inactive{ticks_left: 100_000};
		battle.spawn_cooldown = 100_000;
		battle
	}

	#[test]
	fn god_mode_stops_zombies_hurting_players_but_not_walls(){
		let mut battle = round_in_progress();
		battle.enemies.push(Enemy::new(battle.players[0].game_coord));
		let tile = GridCoord{x: 6, y: 6};
		battle.walls.push(WallSegment::new((tile.top_left(), tile.top_right())));
		let mut chewer = Enemy::new(tile.center());
		chewer.behavior = EnemyBehavior::AttackWalls(0, 1_000_000, Vec::new());
		battle.enemies.push(chewer);
		for _ in 0..TICK_RATE * 5{
			battle.zombie_attacks(true);
		}
		assert_eq!(battle.players[0].health.0, tuning::PLAYER_MAX_HEALTH);
		assert!(battle.walls.is_empty() || battle.walls[0].health.0 < 100, "walls still take damage");
	}

	#[test]
	fn the_god_mode_switch_reaches_the_battle(){
		let mut battle = round_in_progress();
		battle.enemies.push(Enemy::new(battle.players[0].game_coord));
		let mut game = GameObject{
			phase: GameContext::Battle(battle),
			player: Some(Player{device: DeviceId::Keyboard}),
			debug: DebugSettings{ god_mode: true, ..DebugSettings::default() },
		};
		let input = InputManager::new();
		let mut sound = SoundManager::new();
		for _ in 0..TICK_RATE * 3{
			BattleContext::handle_tick(&mut game, &input, &mut sound);
		}
		let GameContext::Battle(battle) = &mut game.phase else { panic!() };
		assert_eq!(battle.players[0].health.0, tuning::PLAYER_MAX_HEALTH);

		game.debug.god_mode = false;
		for _ in 0..TICK_RATE * 3{
			BattleContext::handle_tick(&mut game, &input, &mut sound);
		}
		let GameContext::Battle(battle) = &game.phase else { panic!() };
		assert!(battle.players[0].health.0 < tuning::PLAYER_MAX_HEALTH, "damage resumes when god mode is off");
	}
}

#[cfg(test)]
mod build_tests {
	use super::*;
	use crate::battle_objects::buildables::WallVariant;
	use crate::game_context::Player;

	/// A round in progress: keyboard player on tile (10, 0) facing east, Build in primary
	fn new_game() -> (GameObject, InputManager, SoundManager){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.state = BattleState::Live;
		battle.button.state = ButtonState::Inactive{ticks_left: 100_000};
		battle.spawn_cooldown = 100_000;
		battle.players[0].game_coord = GridCoord{x: 10, y: 0}.center();
		battle.players[0].ability_primary = Build;
		let game = GameObject{ phase: GameContext::Battle(battle), player: Some(Player{device: DeviceId::Keyboard}), debug: DebugSettings::default() };
		(game, InputManager::new(), SoundManager::new())
	}

	fn battle(game: &mut GameObject) -> &mut BattleContext{
		let GameContext::Battle(battle) = &mut game.phase else { panic!("not in battle") };
		battle
	}

	fn tick(game: &mut GameObject, input: &InputManager, sound: &mut SoundManager, times: u32){
		for _ in 0..times{
			BattleContext::handle_tick(game, input, sound);
		}
	}

	fn build_ticks() -> u32{
		tuning::seconds(tuning::BUILD_SECONDS)
	}

	/// The east edge of tile (10, 0)
	fn east_edge() -> (GameCoord, GameCoord){
		let tile = GridCoord{x: 10, y: 0};
		(tile.top_right(), tile.bottom_right())
	}

	/// Hold the build button for a full bar, then let go
	fn build_once(game: &mut GameObject, input: &mut InputManager, sound: &mut SoundManager){
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(game, input, sound, build_ticks());
		input.input_for_test(DeviceId::Keyboard).btn_down = false;
		tick(game, input, sound, 1);
	}

	#[test]
	fn holding_build_for_the_full_bar_places_a_tier_1_wall_on_the_facing_edge(){
		let (mut game, mut input, mut sound) = new_game();
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, build_ticks() - 1);
		assert!(battle(&mut game).walls.is_empty(), "the bar hasn't filled yet");
		tick(&mut game, &input, &mut sound, 1);
		let walls = &battle(&mut game).walls;
		assert_eq!(walls.len(), 1);
		assert!(walls[0].is_on_edge(east_edge()));
		assert_eq!((walls[0].tier, walls[0].health), (1, (100, 100)));
	}

	#[test]
	fn building_again_upgrades_up_to_tier_3_then_stops(){
		let (mut game, mut input, mut sound) = new_game();
		build_once(&mut game, &mut input, &mut sound);
		build_once(&mut game, &mut input, &mut sound);
		assert_eq!((battle(&mut game).walls[0].tier, battle(&mut game).walls[0].health), (2, (200, 200)));
		build_once(&mut game, &mut input, &mut sound);
		assert_eq!((battle(&mut game).walls[0].tier, battle(&mut game).walls[0].health), (3, (300, 300)));

		//at the top tier the bar doesn't even start
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, 1);
		assert!(matches!(battle(&mut game).players[0].state, PlayerState::Standing));
		tick(&mut game, &input, &mut sound, build_ticks() * 2);
		assert_eq!(battle(&mut game).walls.len(), 1);
		assert_eq!(battle(&mut game).walls[0].tier, 3);
	}

	#[test]
	fn upgrading_keeps_existing_damage_and_the_window(){
		let mut wall = WallSegment::new(east_edge());
		wall.health.0 = 40;
		wall.variant = WallVariant::Window;
		assert!(wall.upgrade());
		assert_eq!((wall.tier, wall.health, wall.variant), (2, (140, 200), WallVariant::Window));
		assert!(wall.upgrade());
		assert_eq!(wall.health, (240, 300));
		assert!(!wall.upgrade(), "no tier past 3");
		assert_eq!((wall.tier, wall.health), (3, (240, 300)));
	}

	#[test]
	fn building_from_the_other_side_upgrades_the_same_wall(){
		let (mut game, mut input, mut sound) = new_game();
		build_once(&mut game, &mut input, &mut sound);
		//stand on the neighbouring tile, facing back west at the same edge
		{
			let player = &mut battle(&mut game).players[0];
			player.game_coord = GridCoord{x: 11, y: 0}.center();
			player.snapped_facing_vector = Direction::West;
		}
		build_once(&mut game, &mut input, &mut sound);
		let walls = &battle(&mut game).walls;
		assert_eq!(walls.len(), 1);
		assert_eq!(walls[0].tier, 2);
	}

	#[test]
	fn moving_or_turning_mid_build_cancels_with_no_progress(){
		let (mut game, mut input, mut sound) = new_game();
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, build_ticks() - 2);
		input.input_for_test(DeviceId::Keyboard).dpad_up = true;
		tick(&mut game, &input, &mut sound, 1);
		input.input_for_test(DeviceId::Keyboard).dpad_up = false;
		input.input_for_test(DeviceId::Keyboard).btn_down = false;
		tick(&mut game, &input, &mut sound, 3);
		assert!(battle(&mut game).walls.is_empty());
		//starting again needs a whole new bar
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, 3);
		assert!(battle(&mut game).walls.is_empty());
	}

	#[test]
	fn walls_get_thicker_with_tier(){
		let mut wall = WallSegment::new(east_edge());
		let t1 = wall.thickness();
		wall.upgrade();
		let t2 = wall.thickness();
		wall.upgrade();
		let t3 = wall.thickness();
		assert!(t1 < t2 && t2 < t3);
	}
}

#[cfg(test)]
mod button_freeze_tests {
	use super::*;
	use crate::game_context::Player;

	fn game_with_button(state: ButtonState, frozen: bool) -> GameObject{
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.state = BattleState::Live;
		battle.spawn_cooldown = 100_000;
		battle.button.state = state;
		GameObject{
			phase: GameContext::Battle(battle),
			player: Some(Player{device: DeviceId::Keyboard}),
			debug: DebugSettings{ button_frozen: frozen, ..DebugSettings::default() },
		}
	}

	fn button_state(game: &GameObject) -> ButtonState{
		let GameContext::Battle(battle) = &game.phase else { panic!() };
		battle.button.state.clone()
	}

	fn tick(game: &mut GameObject, times: u32){
		let input = InputManager::new();
		let mut sound = SoundManager::new();
		for _ in 0..times{
			BattleContext::handle_tick(game, &input, &mut sound);
		}
	}

	#[test]
	fn frozen_quiet_button_never_activates(){
		let mut game = game_with_button(ButtonState::Inactive{ticks_left: 5}, true);
		tick(&mut game, TICK_RATE * 120);
		assert_eq!(button_state(&game), ButtonState::Inactive{ticks_left: 5});
	}

	#[test]
	fn frozen_active_countdown_pauses_and_never_loses(){
		let mut game = game_with_button(ButtonState::Active{ticks_left: 3}, true);
		tick(&mut game, TICK_RATE * 120);
		assert_eq!(button_state(&game), ButtonState::Active{ticks_left: 3});
		let GameContext::Battle(battle) = &game.phase else { panic!() };
		assert!(battle.last_survival_ticks.is_none(), "no loss while frozen");
		assert!(battle.survival_ticks > 0, "the round itself keeps running");
	}

	#[test]
	fn unfreezing_resumes_the_countdown(){
		let mut game = game_with_button(ButtonState::Active{ticks_left: 3}, true);
		tick(&mut game, 10);
		game.debug.button_frozen = false;
		tick(&mut game, 5);
		assert!(matches!(button_state(&game), ButtonState::NeverPressed), "countdown ran out: back to setup");
		let GameContext::Battle(battle) = &game.phase else { panic!() };
		assert!(battle.last_survival_ticks.is_some());
	}

	#[test]
	fn frozen_button_can_still_be_pressed_quiet(){
		let mut game = game_with_button(ButtonState::Active{ticks_left: 3}, true);
		let GameContext::Battle(battle) = &mut game.phase else { panic!() };
		battle.players[0].ability_primary = ButtonPress;
		let mut input = InputManager::new();
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		let mut sound = SoundManager::new();
		for _ in 0..tuning::seconds(tuning::PRESS_SECONDS){
			BattleContext::handle_tick(&mut game, &input, &mut sound);
		}
		assert!(matches!(button_state(&game), ButtonState::Inactive{..}));
	}
}

#[cfg(test)]
mod repair_tests {
	use super::*;
	use crate::battle_objects::buildables::WallVariant;
	use crate::game_context::Player;

	/// A round in progress: keyboard player on tile (10, 0) facing east, Repair in primary,
	/// with a tier 1 wall on the east edge of that tile
	fn new_game() -> (GameObject, InputManager, SoundManager){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.state = BattleState::Live;
		battle.button.state = ButtonState::Inactive{ticks_left: 100_000};
		battle.spawn_cooldown = 100_000;
		battle.players[0].game_coord = GridCoord{x: 10, y: 0}.center();
		battle.players[0].ability_primary = Repair;
		battle.walls.push(WallSegment::new(east_edge()));
		let game = GameObject{ phase: GameContext::Battle(battle), player: Some(Player{device: DeviceId::Keyboard}), debug: DebugSettings::default() };
		(game, InputManager::new(), SoundManager::new())
	}

	fn east_edge() -> (GameCoord, GameCoord){
		let tile = GridCoord{x: 10, y: 0};
		(tile.top_right(), tile.bottom_right())
	}

	fn battle(game: &mut GameObject) -> &mut BattleContext{
		let GameContext::Battle(battle) = &mut game.phase else { panic!("not in battle") };
		battle
	}

	fn tick(game: &mut GameObject, input: &InputManager, sound: &mut SoundManager, times: u32){
		for _ in 0..times{
			BattleContext::handle_tick(game, input, sound);
		}
	}

	fn repair_ticks() -> u32{
		tuning::seconds(tuning::REPAIR_SECONDS)
	}

	/// Hold the repair button for a full bar, then let go
	fn repair_once(game: &mut GameObject, input: &mut InputManager, sound: &mut SoundManager){
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(game, input, sound, repair_ticks());
		input.input_for_test(DeviceId::Keyboard).btn_down = false;
		tick(game, input, sound, 1);
	}

	fn wall(game: &mut GameObject) -> WallSegment{
		battle(game).walls[0]
	}

	#[test]
	fn repair_restores_health_in_chunks_before_converting(){
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).walls[0].health.0 = 20;
		repair_once(&mut game, &mut input, &mut sound);
		assert_eq!(wall(&mut game).health, (70, 100));
		repair_once(&mut game, &mut input, &mut sound);
		assert_eq!(wall(&mut game).health, (100, 100), "capped at the tier's max");
		assert_eq!(wall(&mut game).variant, WallVariant::Wall, "repairing doesn't also convert");
	}

	#[test]
	fn full_health_cycle_is_wall_window_door_window_and_never_back_to_wall(){
		let (mut game, mut input, mut sound) = new_game();
		let mut seen = vec![wall(&mut game).variant];
		for _ in 0..5{
			repair_once(&mut game, &mut input, &mut sound);
			seen.push(wall(&mut game).variant);
		}
		use WallVariant::*;
		assert_eq!(seen, vec![Wall, Window, Door, Window, Door, Window]);
	}

	#[test]
	fn conversion_keeps_tier_and_health(){
		let mut segment = WallSegment::new(east_edge());
		segment.upgrade();
		segment.upgrade();
		let before = (segment.tier, segment.health);
		segment.repair();
		segment.repair();
		assert_eq!(segment.variant, WallVariant::Door);
		assert_eq!((segment.tier, segment.health), before);
	}

	#[test]
	fn damaged_window_is_repaired_not_turned_into_a_door(){
		let mut segment = WallSegment::new(east_edge());
		segment.variant = WallVariant::Window;
		segment.health.0 = 90;
		segment.repair();
		assert_eq!((segment.variant, segment.health), (WallVariant::Window, (100, 100)));
	}

	#[test]
	fn repair_on_an_empty_edge_does_not_start(){
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).walls.clear();
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, 1);
		assert!(matches!(battle(&mut game).players[0].state, PlayerState::Standing));
		tick(&mut game, &input, &mut sound, repair_ticks() * 2);
		assert!(battle(&mut game).walls.is_empty(), "repair never places walls");
	}

	#[test]
	fn moving_mid_repair_cancels_with_no_progress(){
		let (mut game, mut input, mut sound) = new_game();
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, repair_ticks() - 2);
		input.input_for_test(DeviceId::Keyboard).dpad_down = true;
		tick(&mut game, &input, &mut sound, 1);
		input.input_for_test(DeviceId::Keyboard).dpad_down = false;
		input.input_for_test(DeviceId::Keyboard).btn_down = false;
		tick(&mut game, &input, &mut sound, 3);
		assert_eq!(battle(&mut game).walls[0].variant, WallVariant::Wall);
	}

	#[test]
	fn the_bar_takes_exactly_the_repair_time(){
		let (mut game, mut input, mut sound) = new_game();
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, repair_ticks() - 1);
		assert_eq!(wall(&mut game).variant, WallVariant::Wall);
		tick(&mut game, &input, &mut sound, 1);
		assert_eq!(wall(&mut game).variant, WallVariant::Window);
	}
}

#[cfg(test)]
mod zombie_ai_tests {
	use super::*;
	use crate::game_context::Player;

	/// Wall in the 3x3 tiles around the button (player 0 spawns inside), with unbreakable walls
	fn walled_in_battle() -> BattleContext{
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.state = BattleState::Live;
		battle.button.state = ButtonState::Inactive{ticks_left: 100_000};
		battle.spawn_cooldown = 100_000;
		for x in -1..=1{
			battle.walls.push(WallSegment::new((GridCoord{x, y: -1}.top_left(), GridCoord{x, y: -1}.top_right())));
			battle.walls.push(WallSegment::new((GridCoord{x, y: 1}.bottom_left(), GridCoord{x, y: 1}.bottom_right())));
		}
		for y in -1..=1{
			battle.walls.push(WallSegment::new((GridCoord{x: -1, y}.top_left(), GridCoord{x: -1, y}.bottom_left())));
			battle.walls.push(WallSegment::new((GridCoord{x: 1, y}.top_right(), GridCoord{x: 1, y}.bottom_right())));
		}
		for wall in battle.walls.iter_mut(){
			wall.health = (1_000_000, 1_000_000);
		}
		battle
	}

	fn run(battle: BattleContext, seconds: u32) -> BattleContext{
		let mut game = GameObject{ phase: GameContext::Battle(battle), player: Some(Player{device: DeviceId::Keyboard}), debug: DebugSettings{ god_mode: true, ..DebugSettings::default() } };
		let input = InputManager::new();
		let mut sound = SoundManager::new();
		for _ in 0..TICK_RATE * seconds{
			BattleContext::handle_tick(&mut game, &input, &mut sound);
		}
		let GameContext::Battle(battle) = game.phase else { panic!() };
		battle
	}

	fn chewing(enemy: &Enemy) -> bool{
		matches!(&enemy.behavior, EnemyBehavior::AttackWalls(_, _, path) if path.is_empty())
	}

	#[test]
	fn zombies_near_a_walled_in_player_chew_the_walls_instead_of_standing_idle(){
		let mut battle = walled_in_battle();
		//well within detection range of the player, who they can't reach
		for (x, y) in [(4, 0), (-4, 0), (0, 4), (0, -4), (3, 3), (-3, -3)]{
			battle.enemies.push(Enemy::new(GridCoord{x, y}.center()));
		}
		let battle = run(battle, 20);
		let chewers = battle.enemies.iter().filter(|enemy| chewing(enemy)).count();
		assert_eq!(chewers, 6, "every zombie should end up chewing a wall");
	}

	#[test]
	fn zombies_join_a_spot_another_zombie_is_already_chewing(){
		let battle = walled_in_battle();
		let wall = battle.walls.iter().find(|wall| wall.is_on_edge((GridCoord{x: 1, y: 0}.top_right(), GridCoord{x: 1, y: 0}.bottom_right()))).unwrap();
		let spot = GridCoord{x: 2, y: 0};
		assert_eq!(near_side_tile(wall, GridCoord{x: 9, y: 0}.center()), spot);
		//a zombie is already standing on the chewing spot; the newcomer comes from far away
		let blocked = vec![spot, GridCoord{x: 9, y: 0}];
		let plan = plan_zombie(GridCoord{x: 9, y: 0}.center(), &[], battle.button.pos, &battle.walls, &blocked);
		let Some(EnemyBehavior::AttackWalls(_, _, path)) = plan else { panic!("expected a path to a wall, got {:?}", plan.map(|_| "something else")) };
		assert_eq!(path.last(), Some(&spot));
	}

	#[test]
	fn with_nobody_alive_zombies_still_head_for_the_button(){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.players[0].state = PlayerState::Dead(1000);
		let plan = plan_zombie(GridCoord{x: 6, y: 0}.center(), &[], battle.button.pos, &battle.walls, &vec![]);
		assert!(matches!(plan, Some(EnemyBehavior::WalkToButton(..))));
	}

	#[test]
	fn a_zombie_with_nowhere_to_go_waits_before_replanning(){
		//boxed in by other zombies, no walls: can't reach the button and there's nothing to chew
		let me = GridCoord{x: 5, y: 5};
		let blocked = vec![me.to_north(1), me.to_south(1), me.to_east(1), me.to_west(1)];
		assert!(plan_zombie(me.center(), &[], GridCoord{x: 0, y: 0}, &vec![], &blocked).is_none());

		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.state = BattleState::Live;
		battle.button.state = ButtonState::Inactive{ticks_left: 100_000};
		battle.spawn_cooldown = 100_000;
		battle.players[0].state = PlayerState::Dead(100_000);
		battle.enemies.push(Enemy::new(me.center()));
		for tile in &blocked{
			let mut neighbour = Enemy::new(tile.center());
			neighbour.behavior = EnemyBehavior::Waiting(1_000_000);
			battle.enemies.push(neighbour);
		}
		let battle = run(battle, 1);
		assert!(matches!(battle.enemies[0].behavior, EnemyBehavior::Waiting(_)), "should be waiting, not re-planning every tick");
	}

	#[test]
	fn zombies_that_walk_up_to_a_wall_actually_damage_it(){
		//real movement, not a zombie placed on a tile centre. These start points leave zombies
		//stopped at the edge of their chewing tile if they don't walk on to its centre.
		for start in [GridCoord{x: 2, y: 9}, GridCoord{x: 7, y: 6}, GridCoord{x: -6, y: -7}]{
			let mut battle = walled_in_battle();
			for wall in battle.walls.iter_mut(){
				wall.health = (100, 100);
			}
			battle.enemies.push(Enemy::new(start.center()));
			let battle = run(battle, 20);
			let damage: usize = battle.walls.iter().map(|wall| wall.health.1 - wall.health.0).sum::<usize>()
				+ (12 - battle.walls.len()) * 100;
			assert!(damage > 0, "zombie from {:?} never damaged a wall", start);
			let zombie = &battle.enemies[0];
			let nearest = battle.walls.iter().map(|wall| wall_midpoint(wall).pythagorean_distance_to(&zombie.pos)).fold(f32::MAX, f32::min);
			assert!(!chewing(zombie) || nearest <= 12.0, "chewing zombie from {:?} is {} units from the wall", start, nearest);
		}
	}
}

#[cfg(test)]
mod ranged_tests {
	use super::*;
	use crate::battle_objects::buildables::WallVariant;
	use crate::game_context::Player;

	const TOUGH: u32 = 1000;

	/// A round in progress: keyboard player on tile (10, 0) facing east, Ranged in primary
	fn new_game() -> (GameObject, InputManager, SoundManager){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.state = BattleState::Live;
		battle.button.state = ButtonState::Inactive{ticks_left: 100_000};
		battle.spawn_cooldown = 100_000;
		battle.players[0].game_coord = GridCoord{x: 10, y: 0}.center();
		battle.players[0].facing_vector = 0.0;
		battle.players[0].snapped_facing_vector = Direction::East;
		battle.players[0].ability_primary = RangeAttack;
		let game = GameObject{ phase: GameContext::Battle(battle), player: Some(Player{device: DeviceId::Keyboard}), debug: DebugSettings::default() };
		(game, InputManager::new(), SoundManager::new())
	}

	fn battle(game: &mut GameObject) -> &mut BattleContext{
		let GameContext::Battle(battle) = &mut game.phase else { panic!("not in battle") };
		battle
	}

	fn tick(game: &mut GameObject, input: &InputManager, sound: &mut SoundManager, times: u32){
		for _ in 0..times{
			BattleContext::handle_tick(game, input, sound);
		}
	}

	/// A zombie that stays put for the test. It's given extra health so tests can see who was
	/// hit, since a normal zombie dies to one shot
	fn zombie_at(game: &mut GameObject, pos: GameCoord){
		let mut zombie = Enemy::new(pos);
		zombie.behavior = EnemyBehavior::Waiting(1_000_000);
		zombie.attack_cooldown = 1_000_000;
		zombie.health = (TOUGH, TOUGH);
		battle(game).enemies.push(zombie);
	}

	fn healths(game: &mut GameObject) -> Vec<u32>{
		battle(game).enemies.iter().map(|enemy| enemy.health.0).collect()
	}

	/// Aim for a few ticks, then release
	fn shoot(game: &mut GameObject, input: &mut InputManager, sound: &mut SoundManager){
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(game, input, sound, 5);
		input.input_for_test(DeviceId::Keyboard).btn_down = false;
		tick(game, input, sound, 1);
	}

	fn recover(game: &mut GameObject, input: &InputManager, sound: &mut SoundManager){
		tick(game, input, sound, tuning::seconds(tuning::RANGED_RECOVERY_SECONDS) + 1);
	}

	#[test]
	fn holding_aims_and_releasing_fires(){
		let (mut game, mut input, mut sound) = new_game();
		zombie_at(&mut game, GridCoord{x: 14, y: 0}.center());
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, 20);
		assert_eq!(healths(&mut game), vec![TOUGH], "nothing happens while aiming");
		assert!(matches!(battle(&mut game).players[0].state, PlayerState::RangeTargeting));
		input.input_for_test(DeviceId::Keyboard).btn_down = false;
		tick(&mut game, &input, &mut sound, 1);
		assert_eq!(healths(&mut game), vec![TOUGH - tuning::RANGED_DAMAGE]);
		assert_eq!(battle(&mut game).friendly_projectiles.len(), 1, "an arrow flies out");
	}

	#[test]
	fn shots_come_no_faster_than_the_recovery(){
		let (mut game, mut input, mut sound) = new_game();
		zombie_at(&mut game, GridCoord{x: 14, y: 0}.center());
		shoot(&mut game, &mut input, &mut sound);
		//straight away again: still recovering, so this press is ignored
		shoot(&mut game, &mut input, &mut sound);
		assert_eq!(healths(&mut game), vec![TOUGH - tuning::RANGED_DAMAGE]);
		recover(&mut game, &input, &mut sound);
		shoot(&mut game, &mut input, &mut sound);
		assert_eq!(healths(&mut game), vec![TOUGH - 2 * tuning::RANGED_DAMAGE]);
	}

	#[test]
	fn one_shot_kills_a_normal_zombie(){
		let (mut game, mut input, mut sound) = new_game();
		zombie_at(&mut game, GridCoord{x: 14, y: 0}.center());
		battle(&mut game).enemies[0].health = Enemy::new(GameCoord{x: 0, y: 0}).health;
		shoot(&mut game, &mut input, &mut sound);
		assert!(battle(&mut game).enemies.is_empty());
	}

	#[test]
	fn zombies_outside_the_cone_are_missed_and_the_arrow_flies_to_full_range(){
		let (mut game, mut input, mut sound) = new_game();
		zombie_at(&mut game, GridCoord{x: 12, y: 2}.center()); //45 degrees off the aim
		shoot(&mut game, &mut input, &mut sound);
		assert_eq!(healths(&mut game), vec![TOUGH]);
		let arrow = &battle(&mut game).friendly_projectiles[0];
		let range = (tuning::RANGED_RANGE_TILES * GridCoord::grid_size() as f32) as i32;
		assert_eq!(arrow.target_pos, GameCoord{x: GridCoord{x: 10, y: 0}.center().x + range, y: 0});
	}

	#[test]
	fn the_zombie_closest_to_the_centre_of_the_aim_is_chosen_over_a_nearer_one(){
		let (mut game, mut input, mut sound) = new_game();
		zombie_at(&mut game, GameCoord{x: GridCoord{x: 12, y: 0}.center().x, y: 8}); //nearer, about 11 degrees off
		zombie_at(&mut game, GridCoord{x: 15, y: 0}.center()); //further, dead centre
		shoot(&mut game, &mut input, &mut sound);
		assert_eq!(healths(&mut game), vec![TOUGH, TOUGH - tuning::RANGED_DAMAGE]);
	}

	#[test]
	fn walls_and_doors_block_shots_but_windows_do_not(){
		for (variant, expect_hit) in [(WallVariant::Wall, false), (WallVariant::Door, false), (WallVariant::Window, true)]{
			let (mut game, mut input, mut sound) = new_game();
			let tile = GridCoord{x: 11, y: 0};
			let mut wall = WallSegment::new((tile.top_right(), tile.bottom_right()));
			wall.variant = variant;
			battle(&mut game).walls.push(wall);
			zombie_at(&mut game, GridCoord{x: 13, y: 0}.center());
			shoot(&mut game, &mut input, &mut sound);
			let expected = if expect_hit { TOUGH - tuning::RANGED_DAMAGE } else { TOUGH };
			assert_eq!(healths(&mut game), vec![expected], "{:?}", variant);
		}
	}

	#[test]
	fn zombies_beyond_sight_need_vision_or_a_spotter(){
		//8 tiles away: within shooting range, beyond normal 5-tile sight
		let far = GridCoord{x: 18, y: 0}.center();

		let (mut game, mut input, mut sound) = new_game();
		zombie_at(&mut game, far);
		shoot(&mut game, &mut input, &mut sound);
		assert_eq!(healths(&mut game), vec![TOUGH], "nobody can see it, so it can't be shot");

		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).players[0].ability_secondary = Vision;
		zombie_at(&mut game, far);
		shoot(&mut game, &mut input, &mut sound);
		assert_eq!(healths(&mut game), vec![TOUGH - tuning::RANGED_DAMAGE], "Vision extends sight far enough");

		let (mut game, mut input, mut sound) = new_game();
		let mut spotter = BattlePlayerContext::new(DeviceId::Gamepad(1), 1);
		spotter.game_coord = GridCoord{x: 15, y: 0}.center();
		spotter.snapped_facing_vector = Direction::East;
		battle(&mut game).players.push(spotter);
		zombie_at(&mut game, far);
		shoot(&mut game, &mut input, &mut sound);
		assert_eq!(healths(&mut game), vec![TOUGH - tuning::RANGED_DAMAGE], "a teammate can spot for the archer");
	}

	#[test]
	fn aiming_moves_at_half_speed_and_turns_to_face_the_movement(){
		let (mut game, mut input, mut sound) = new_game();
		zombie_at(&mut game, GridCoord{x: 10, y: -4}.center()); //due north
		let start = battle(&mut game).players[0].game_coord;
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, 2);
		input.input_for_test(DeviceId::Keyboard).dpad_up = true;
		tick(&mut game, &input, &mut sound, 10);
		input.input_for_test(DeviceId::Keyboard).dpad_up = false;
		let aimed = battle(&mut game).players[0].game_coord;
		let running_distance = BattlePlayerContext::running_speed() * 10.0;
		assert_eq!(aimed.x, start.x);
		assert_eq!(start.y - aimed.y, (running_distance * tuning::AIMING_SPEED_FACTOR) as i32, "half of running speed");
		input.input_for_test(DeviceId::Keyboard).btn_down = false;
		tick(&mut game, &input, &mut sound, 1);
		assert_eq!(healths(&mut game), vec![TOUGH - tuning::RANGED_DAMAGE], "turned north and hit the zombie there");
	}

	#[test]
	fn running_is_twice_as_fast_as_aiming(){
		let (mut game, mut input, mut sound) = new_game();
		let start = battle(&mut game).players[0].game_coord;
		input.input_for_test(DeviceId::Keyboard).dpad_up = true;
		tick(&mut game, &input, &mut sound, 10);
		let ran = start.y - battle(&mut game).players[0].game_coord.y;
		assert_eq!(ran, (BattlePlayerContext::running_speed() * 10.0) as i32);
	}

	#[test]
	fn slow_diagonal_movement_is_not_lost_to_rounding(){
		let mut player = BattlePlayerContext::new(DeviceId::Keyboard, 0);
		let start = player.game_coord;
		for _ in 0..100{
			player.step(std::f32::consts::FRAC_PI_4, 1.5);
		}
		//150 units along the diagonal is about 106 along each axis
		assert!((player.game_coord.x - start.x - 106).abs() <= 1, "moved {} in x", player.game_coord.x - start.x);
		assert!((start.y - player.game_coord.y - 106).abs() <= 1, "moved {} in y", start.y - player.game_coord.y);
	}

	#[test]
	fn pressing_the_other_button_cancels_the_shot(){
		let (mut game, mut input, mut sound) = new_game();
		zombie_at(&mut game, GridCoord{x: 14, y: 0}.center());
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, 5);
		input.input_for_test(DeviceId::Keyboard).btn_right = true;
		tick(&mut game, &input, &mut sound, 1);
		input.input_for_test(DeviceId::Keyboard).btn_down = false;
		input.input_for_test(DeviceId::Keyboard).btn_right = false;
		tick(&mut game, &input, &mut sound, 2);
		assert_eq!(healths(&mut game), vec![TOUGH]);
		assert!(battle(&mut game).friendly_projectiles.is_empty());
	}

	#[test]
	fn ranged_does_nothing_during_setup(){
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).button.state = ButtonState::NeverPressed;
		zombie_at(&mut game, GridCoord{x: 14, y: 0}.center());
		shoot(&mut game, &mut input, &mut sound);
		assert_eq!(healths(&mut game), vec![TOUGH]);
	}

	#[test]
	fn arrows_fly_to_their_target_and_disappear(){
		let (mut game, mut input, mut sound) = new_game();
		zombie_at(&mut game, GridCoord{x: 14, y: 0}.center());
		shoot(&mut game, &mut input, &mut sound);
		assert_eq!(battle(&mut game).friendly_projectiles.len(), 1);
		tick(&mut game, &input, &mut sound, 20);
		assert!(battle(&mut game).friendly_projectiles.is_empty());
	}

	#[test]
	fn a_spotter_seeing_through_does_not_let_shots_pass_through_a_wall(){
		let (mut game, mut input, mut sound) = new_game();
		//wall right in front of the archer; a teammate on the far side can see the zombie
		let tile = GridCoord{x: 10, y: 0};
		battle(&mut game).walls.push(WallSegment::new((tile.top_right(), tile.bottom_right())));
		let mut spotter = BattlePlayerContext::new(DeviceId::Gamepad(1), 1);
		spotter.game_coord = GridCoord{x: 12, y: 0}.center();
		spotter.snapped_facing_vector = Direction::East;
		battle(&mut game).players.push(spotter);
		zombie_at(&mut game, GridCoord{x: 14, y: 0}.center());
		assert!(battle(&mut game).get_visible_squares().contains(&GridCoord{x: 14, y: 0}), "the spotter sees it");
		shoot(&mut game, &mut input, &mut sound);
		assert_eq!(healths(&mut game), vec![TOUGH], "but the archer's line of fire is blocked");
	}
}

#[cfg(test)]
mod vision_tests {
	use super::*;
	use crate::battle_objects::buildables::WallVariant;

	/// One player on tile (10, 0), facing east
	fn battle_with_player(vision: bool) -> BattleContext{
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.players[0].game_coord = GridCoord{x: 10, y: 0}.center();
		battle.players[0].snapped_facing_vector = Direction::East;
		battle.players[0].facing_vector = 0.0;
		if vision{
			battle.players[0].ability_secondary = Vision;
		}
		battle
	}

	/// The block of tiles within `radius` of the player's tile
	fn block(radius: i32) -> Vec<GridCoord>{
		let mut tiles = Vec::new();
		for dx in -radius..=radius{
			for dy in -radius..=radius{
				tiles.push(GridCoord{x: 10 + dx, y: dy});
			}
		}
		tiles
	}

	#[test]
	fn normal_near_sight_is_the_3x3_block(){
		let battle = battle_with_player(false);
		let visible = battle.get_visible_squares();
		for tile in block(1){
			assert!(visible.contains(&tile), "{:?} should be visible", tile);
		}
		//two tiles behind and two to the side are outside the 3x3 and the forward cone
		for tile in [GridCoord{x: 8, y: 0}, GridCoord{x: 10, y: 2}, GridCoord{x: 10, y: -2}, GridCoord{x: 8, y: 2}]{
			assert!(!visible.contains(&tile), "{:?} should be hidden", tile);
		}
	}

	#[test]
	fn vision_widens_near_sight_to_the_5x5_block(){
		let battle = battle_with_player(true);
		let visible = battle.get_visible_squares();
		for tile in block(2){
			assert!(visible.contains(&tile), "{:?} should be visible", tile);
		}
		assert!(!visible.contains(&GridCoord{x: 7, y: 0}), "three tiles behind is still out of sight");
	}

	#[test]
	fn vision_still_extends_the_cone_to_10_tiles(){
		let normal = battle_with_player(false).get_visible_squares();
		let vision = battle_with_player(true).get_visible_squares();
		assert!(normal.contains(&GridCoord{x: 15, y: 0}) && !normal.contains(&GridCoord{x: 16, y: 0}));
		assert!(vision.contains(&GridCoord{x: 20, y: 0}) && !vision.contains(&GridCoord{x: 21, y: 0}));
	}

	#[test]
	fn walls_cut_off_near_sight_but_windows_do_not(){
		for (variant, hidden) in [(WallVariant::Wall, true), (WallVariant::Door, true), (WallVariant::Window, false)]{
			let mut battle = battle_with_player(true);
			//wall on the player's back (west) edge
			let tile = GridCoord{x: 10, y: 0};
			let mut wall = WallSegment::new((tile.top_left(), tile.bottom_left()));
			wall.variant = variant;
			battle.walls.push(wall);
			let visible = battle.get_visible_squares();
			for behind in [GridCoord{x: 9, y: 0}, GridCoord{x: 8, y: 0}]{
				assert_eq!(!visible.contains(&behind), hidden, "{:?} behind a {:?}", behind, variant);
			}
			assert!(visible.contains(&GridCoord{x: 10, y: 2}), "tiles not behind the wall are unaffected");
		}
	}

	#[test]
	fn the_camera_keeps_the_whole_near_sight_block_on_screen(){
		let mut battle = battle_with_player(true);
		//far enough west that the camera has to zoom out, facing east: the block behind them is
		//the furthest thing from the button
		battle.players[0].game_coord = GridCoord{x: -40, y: 0}.center();
		let centre = battle.button.pos.center();
		for _ in 0..300{
			battle.camera_state.follow_players(&battle.players, &battle.wards, centre);
		}
		let back_edge = GridCoord{x: -42, y: 0}.top_left().x;
		let pixels_from_centre = ((centre.x - back_edge) as f32 * battle.camera_state.scale) as u32;
		assert!(pixels_from_centre <= battle.camera_state.viewport.0 / 2, "the back of the 5x5 block is off screen");
	}
}

#[cfg(test)]
mod heal_tests {
	use super::*;
	use crate::game_context::Player;

	/// A round in progress: keyboard player (the healer) on tile (10, 0) facing east, Heal in primary
	fn new_game() -> (GameObject, InputManager, SoundManager){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.state = BattleState::Live;
		battle.button.state = ButtonState::Inactive{ticks_left: 100_000};
		battle.spawn_cooldown = 100_000;
		battle.players[0].game_coord = GridCoord{x: 10, y: 0}.center();
		battle.players[0].snapped_facing_vector = Direction::East;
		battle.players[0].ability_primary = Heal;
		let game = GameObject{ phase: GameContext::Battle(battle), player: Some(Player{device: DeviceId::Keyboard}), debug: DebugSettings::default() };
		(game, InputManager::new(), SoundManager::new())
	}

	fn battle(game: &mut GameObject) -> &mut BattleContext{
		let GameContext::Battle(battle) = &mut game.phase else { panic!("not in battle") };
		battle
	}

	fn tick(game: &mut GameObject, input: &InputManager, sound: &mut SoundManager, times: u32){
		for _ in 0..times{
			BattleContext::handle_tick(game, input, sound);
		}
	}

	fn heal_ticks() -> u32{
		tuning::seconds(tuning::HEAL_SECONDS)
	}

	/// Hold heal for a full bar, then let go
	fn heal_once(game: &mut GameObject, input: &mut InputManager, sound: &mut SoundManager){
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(game, input, sound, heal_ticks());
		input.input_for_test(DeviceId::Keyboard).btn_down = false;
		tick(game, input, sound, 1);
	}

	/// Add a teammate standing on `tile` with `health`
	fn teammate(game: &mut GameObject, slot: usize, tile: GridCoord, health: u32) -> usize{
		let mut player = BattlePlayerContext::new(DeviceId::Gamepad(slot as u32), slot);
		player.game_coord = tile.center();
		player.health.0 = health;
		battle(game).players.push(player);
		battle(game).players.len() - 1
	}

	fn health(game: &mut GameObject, index: usize) -> u32{
		battle(game).players[index].health.0
	}

	#[test]
	fn heals_every_hurt_teammate_next_to_the_healer_in_any_direction(){
		let (mut game, mut input, mut sound) = new_game();
		//behind (west), diagonal, and two tiles away (too far)
		let behind = teammate(&mut game, 1, GridCoord{x: 9, y: 0}, 50);
		let diagonal = teammate(&mut game, 2, GridCoord{x: 11, y: 1}, 90);
		let far = teammate(&mut game, 3, GridCoord{x: 12, y: 0}, 50);
		heal_once(&mut game, &mut input, &mut sound);
		assert_eq!(health(&mut game, behind), 75, "facing doesn't matter");
		assert_eq!(health(&mut game, diagonal), 100, "capped at max health");
		assert_eq!(health(&mut game, far), 50, "two tiles away isn't next to the healer");
		assert!(battle(&mut game).wards.is_empty(), "healing someone doesn't also plant a ward");
	}

	#[test]
	fn a_teammate_partly_on_a_neighbouring_tile_counts(){
		let (mut game, mut input, mut sound) = new_game();
		let index = teammate(&mut game, 1, GridCoord{x: 12, y: 0}, 50);
		//shifted 6 units back towards the healer: centre on tile 12, body overlapping tile 11
		battle(&mut game).players[index].game_coord.x -= 6;
		heal_once(&mut game, &mut input, &mut sound);
		assert_eq!(health(&mut game, index), 75);
	}

	#[test]
	fn the_healer_cannot_heal_themselves(){
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).players[0].health.0 = 40;
		heal_once(&mut game, &mut input, &mut sound);
		assert_eq!(health(&mut game, 0), 40);
		assert_eq!(battle(&mut game).wards.len(), 1, "nobody else to heal, so it planted a ward");
	}

	#[test]
	fn dead_teammates_are_not_healed(){
		let (mut game, mut input, mut sound) = new_game();
		let index = teammate(&mut game, 1, GridCoord{x: 11, y: 0}, 0);
		battle(&mut game).players[index].state = PlayerState::Dead(1_000_000);
		heal_once(&mut game, &mut input, &mut sound);
		assert_eq!(health(&mut game, index), 0);
	}

	#[test]
	fn with_nobody_to_heal_a_ward_goes_on_the_healers_tile_and_lights_up_around_it(){
		let (mut game, mut input, mut sound) = new_game();
		heal_once(&mut game, &mut input, &mut sound);
		let wards = battle(&mut game).wards.clone();
		assert_eq!(wards.len(), 1);
		assert_eq!(wards[0].pos, GridCoord{x: 10, y: 0});
		//walk well away and face away: the ward still shows the 3x3 block around it
		battle(&mut game).players[0].game_coord = GridCoord{x: 40, y: 0}.center();
		let visible = battle(&mut game).get_visible_squares();
		for dx in -1..=1{
			for dy in -1..=1{
				assert!(visible.contains(&GridCoord{x: 10 + dx, y: dy}));
			}
		}
		assert!(!visible.contains(&GridCoord{x: 12, y: 0}), "only the 3x3 block");
	}

	#[test]
	fn no_ward_on_the_button(){
		let tile = GridCoord{x: 0, y: 0};
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).players[0].game_coord = tile.center();
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, 1);
		assert!(matches!(battle(&mut game).players[0].state, PlayerState::Standing), "the bar shouldn't start on {:?}", tile);
		tick(&mut game, &input, &mut sound, heal_ticks() * 2);
		assert!(battle(&mut game).wards.is_empty());
	}

	#[test]
	fn no_ward_on_an_ability_tile_where_the_button_learns_instead(){
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).players[0].game_coord = GridCoord{x: -1, y: -2}.center();
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, 1);
		assert!(matches!(battle(&mut game).players[0].state, PlayerState::Learning(..)), "ability tiles teach abilities");
		tick(&mut game, &input, &mut sound, heal_ticks() * 2);
		assert!(battle(&mut game).wards.is_empty());
	}

	#[test]
	fn healing_still_works_on_the_button_tile(){
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).players[0].game_coord = GridCoord{x: 0, y: 0}.center();
		let index = teammate(&mut game, 1, GridCoord{x: 1, y: 0}, 50);
		heal_once(&mut game, &mut input, &mut sound);
		assert_eq!(health(&mut game, index), 75);
	}

	#[test]
	fn a_third_ward_replaces_the_healers_oldest_and_leaves_other_healers_alone(){
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).wards.push(Ward::new(GridCoord{x: 30, y: 30}, 1, Color::BLUE));
		for x in [10, 12, 14]{
			battle(&mut game).players[0].game_coord = GridCoord{x, y: 0}.center();
			heal_once(&mut game, &mut input, &mut sound);
		}
		let mine: Vec<GridCoord> = battle(&mut game).wards.iter().filter(|ward| ward.owner_slot == 0).map(|ward| ward.pos).collect();
		assert_eq!(mine, vec![GridCoord{x: 12, y: 0}, GridCoord{x: 14, y: 0}]);
		assert!(battle(&mut game).wards.iter().any(|ward| ward.owner_slot == 1), "another healer's ward is untouched");
	}

	#[test]
	fn planting_on_an_existing_ward_refreshes_it_instead_of_stacking(){
		let (mut game, mut input, mut sound) = new_game();
		heal_once(&mut game, &mut input, &mut sound);
		tick(&mut game, &input, &mut sound, TICK_RATE * 20);
		let before = battle(&mut game).wards[0].ticks_left;
		heal_once(&mut game, &mut input, &mut sound);
		let wards = &battle(&mut game).wards;
		assert_eq!(wards.len(), 1);
		assert!(wards[0].ticks_left > before, "the timer was refreshed");
	}

	#[test]
	fn wards_fade_after_45_seconds(){
		let (mut game, mut input, mut sound) = new_game();
		heal_once(&mut game, &mut input, &mut sound);
		battle(&mut game).players[0].game_coord = GridCoord{x: 40, y: 0}.center();
		tick(&mut game, &input, &mut sound, tuning::seconds(tuning::WARD_SECONDS) - 5);
		assert_eq!(battle(&mut game).wards.len(), 1);
		assert!(battle(&mut game).wards[0].is_fading());
		tick(&mut game, &input, &mut sound, 10);
		assert!(battle(&mut game).wards.is_empty());
	}

	#[test]
	fn moving_cancels_the_heal(){
		let (mut game, mut input, mut sound) = new_game();
		let index = teammate(&mut game, 1, GridCoord{x: 11, y: 0}, 50);
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, heal_ticks() - 2);
		input.input_for_test(DeviceId::Keyboard).dpad_up = true;
		tick(&mut game, &input, &mut sound, 1);
		input.input_for_test(DeviceId::Keyboard).dpad_up = false;
		input.input_for_test(DeviceId::Keyboard).btn_down = false;
		tick(&mut game, &input, &mut sound, 3);
		assert_eq!(health(&mut game, index), 50);
	}

	#[test]
	fn heal_does_nothing_during_setup(){
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).button.state = ButtonState::NeverPressed;
		//connect the teammate's controller, or setup removes them as disconnected
		input.input_for_test(DeviceId::Gamepad(1));
		let index = teammate(&mut game, 1, GridCoord{x: 11, y: 0}, 50);
		heal_once(&mut game, &mut input, &mut sound);
		assert_eq!(health(&mut game, index), 50);
		assert!(battle(&mut game).wards.is_empty());
	}

	#[test]
	fn losing_clears_the_wards(){
		let (mut game, mut input, mut sound) = new_game();
		heal_once(&mut game, &mut input, &mut sound);
		battle(&mut game).reset_after_loss();
		assert!(battle(&mut game).wards.is_empty());
	}

	#[test]
	fn the_camera_keeps_wards_and_what_they_reveal_on_screen(){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		//the player stays by the button; a ward far to the west
		let ward_tile = GridCoord{x: -40, y: 0};
		battle.wards.push(Ward::new(ward_tile, 0, Color::RED));
		let centre = battle.button.pos.center();
		for _ in 0..300{
			battle.camera_state.follow_players(&battle.players, &battle.wards, centre);
		}
		let zoomed_out = battle.camera_state.scale;
		let far_edge = ward_tile.offset((-tuning::WARD_SIGHT_RADIUS, 0)).top_left().x;
		let pixels_from_centre = ((centre.x - far_edge) as f32 * zoomed_out) as u32;
		assert!(pixels_from_centre <= battle.camera_state.viewport.0 / 2, "the ward's block is off screen");

		//once the ward fades, the camera comes back in
		battle.wards.clear();
		for _ in 0..300{
			battle.camera_state.follow_players(&battle.players, &battle.wards, centre);
		}
		assert!(battle.camera_state.scale > 1.0, "back to full zoom (was {} with the ward)", zoomed_out);
	}
}

#[cfg(test)]
mod zombie_sprite_tests {
	use super::*;
	use crate::battle_objects::sprites::{self, ATTACK_ROW, WALK_ROW, ZOMBIE_ATTACK_FRAME_TICKS, ZOMBIE_WALK_FRAME_TICKS};
	use crate::game_context::Player;

	#[test]
	fn a_still_zombie_shows_the_standing_frame_for_its_facing(){
		let mut zombie = Enemy::new(GameCoord{x: 0, y: 0});
		for (facing, row) in [(Direction::South, 0), (Direction::North, 1), (Direction::East, 2), (Direction::West, 3)]{
			zombie.snapped_facing_vector = facing;
			assert_eq!(zombie.sprite_cell(), (0, WALK_ROW + row));
		}
	}

	#[test]
	fn walking_steps_through_the_four_walk_frames_and_loops(){
		let mut zombie = Enemy::new(GameCoord{x: 0, y: 0});
		zombie.moving = true;
		let mut columns = Vec::new();
		for ticks in (0..5).map(|step| step * ZOMBIE_WALK_FRAME_TICKS){
			zombie.walk_ticks = ticks;
			columns.push(zombie.sprite_cell().0);
		}
		assert_eq!(columns, vec![0, 1, 2, 3, 0]);
	}

	#[test]
	fn an_attack_plays_windup_swipe_recover_then_goes_back_to_walking_rows(){
		let mut zombie = Enemy::new(GameCoord{x: 0, y: 0});
		zombie.start_attack(GameCoord{x: 50, y: 0});
		assert_eq!(zombie.snapped_facing_vector, Direction::East);
		let east = sprites::facing_row(Direction::East);
		let mut cells = Vec::new();
		while zombie.attack_anim > 0{
			cells.push(zombie.sprite_cell());
			zombie.attack_anim -= 1;
		}
		let f = ZOMBIE_ATTACK_FRAME_TICKS as usize;
		assert_eq!(cells.len(), 3 * f);
		assert_eq!((cells[0], cells[f], cells[2 * f]), ((0, ATTACK_ROW + east), (1, ATTACK_ROW + east), (2, ATTACK_ROW + east)));
		assert_eq!(zombie.sprite_cell(), (0, WALK_ROW + east));
	}

	#[test]
	fn zombies_face_the_main_direction_of_what_they_move_towards(){
		let mut zombie = Enemy::new(GameCoord{x: 0, y: 0});
		for (target, facing) in [
			(GameCoord{x: 10, y: 3}, Direction::East), (GameCoord{x: -10, y: 3}, Direction::West),
			(GameCoord{x: 2, y: 10}, Direction::South), (GameCoord{x: 2, y: -10}, Direction::North),
		]{
			zombie.face_towards(target);
			assert_eq!(zombie.snapped_facing_vector, facing, "towards {:?}", target);
		}
	}

	fn run(battle: BattleContext, ticks: u32) -> BattleContext{
		let mut game = GameObject{ phase: GameContext::Battle(battle), player: Some(Player{device: DeviceId::Keyboard}), debug: DebugSettings{ god_mode: true, ..DebugSettings::default() } };
		let input = InputManager::new();
		let mut sound = SoundManager::new();
		for _ in 0..ticks{
			BattleContext::handle_tick(&mut game, &input, &mut sound);
		}
		let GameContext::Battle(battle) = game.phase else { panic!() };
		battle
	}

	fn round_in_progress() -> BattleContext{
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.state = BattleState::Live;
		battle.button.state = ButtonState::Inactive{ticks_left: 100_000};
		battle.spawn_cooldown = 100_000;
		battle
	}

	#[test]
	fn a_zombie_walking_in_from_the_east_faces_west_and_animates(){
		let mut battle = round_in_progress();
		battle.players[0].state = PlayerState::Dead(100_000); //nobody to chase: it heads for the button
		battle.enemies.push(Enemy::new(GridCoord{x: 12, y: 0}.center()));
		let battle = run(battle, 20);
		let zombie = &battle.enemies[0];
		assert!(zombie.moving);
		assert_eq!(zombie.snapped_facing_vector, Direction::West);
		assert!(zombie.walk_ticks > 10);
	}

	#[test]
	fn a_zombie_hitting_a_player_faces_them_and_plays_its_attack(){
		let mut battle = round_in_progress();
		let player_pos = battle.players[0].game_coord;
		battle.enemies.push(Enemy::new(GameCoord{x: player_pos.x, y: player_pos.y + 12}));
		battle.zombie_attacks(true);
		let zombie = &battle.enemies[0];
		assert_eq!(zombie.snapped_facing_vector, Direction::North);
		assert_eq!(zombie.attack_anim, sprites::ZOMBIE_ATTACK_TICKS);
	}

	#[test]
	fn a_zombie_chewing_a_wall_plays_its_attack_facing_the_wall(){
		let mut battle = round_in_progress();
		let tile = GridCoord{x: 6, y: 6};
		battle.walls.push(WallSegment::new((tile.top_left(), tile.bottom_left())));
		let mut zombie = Enemy::new(tile.center());
		zombie.behavior = EnemyBehavior::AttackWalls(0, 1_000_000, Vec::new());
		battle.enemies.push(zombie);
		battle.zombie_attacks(false);
		assert_eq!(battle.enemies[0].snapped_facing_vector, Direction::West);
		assert!(battle.enemies[0].attack_anim > 0);
	}
}

#[cfg(test)]
mod hero_sprite_tests {
	use super::*;
	use crate::battle_objects::sprites::{self, *};
	use crate::game_context::Player;

	fn hero_facing(facing: Direction) -> BattlePlayerContext{
		let mut player = BattlePlayerContext::new(DeviceId::Keyboard, 0);
		player.snapped_facing_vector = facing;
		player
	}

	#[test]
	fn each_state_shows_its_animation_row_for_the_facing(){
		let west = sprites::facing_row(Direction::West);
		let mut player = hero_facing(Direction::West);
		let cases = [
			(PlayerState::Standing, HERO_STAND_ROW),
			(PlayerState::Running, HERO_WALK_ROW),
			(PlayerState::MeleeAttacking(0, 12), HERO_MELEE_ROW),
			(PlayerState::RangeTargeting, HERO_RANGED_ROW),
			(PlayerState::RangeAttacking(0, 18), HERO_RANGED_ROW),
			(PlayerState::BuildPlacing(1, 45), HERO_BUILD_ROW),
			(PlayerState::Repairing(1, 45), HERO_REPAIR_ROW),
			(PlayerState::Healing(1, 30), HERO_HEAL_ROW),
			(PlayerState::ButtonPressing(1, 75), HERO_HEAL_ROW),
			(PlayerState::Learning(ActionButton::Primary, 3, 30), HERO_STAND_ROW),
		];
		for (state, row) in cases{
			player.state = state;
			assert_eq!(player.sprite_cell().1, row + west, "{:?}", state);
		}
	}

	#[test]
	fn melee_plays_windup_slash_recover_across_the_recovery(){
		let mut player = hero_facing(Direction::South);
		let max = 12;
		let frames: Vec<u32> = (0..max).map(|cur| { player.state = PlayerState::MeleeAttacking(cur, max); player.sprite_cell().0 }).collect();
		assert_eq!(frames, vec![0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2]);
	}

	#[test]
	fn aiming_holds_the_drawn_bow_then_release_then_lowered(){
		let mut player = hero_facing(Direction::South);
		player.state = PlayerState::RangeTargeting;
		assert_eq!(player.sprite_cell().0, 0);
		player.state = PlayerState::RangeAttacking(0, 18);
		assert_eq!(player.sprite_cell().0, 1);
		player.state = PlayerState::RangeAttacking(10, 18);
		assert_eq!(player.sprite_cell().0, 2);
	}

	#[test]
	fn looping_actions_alternate_their_two_frames_and_press_holds_hands_out(){
		let mut player = hero_facing(Direction::South);
		let frames: Vec<u32> = [0, 7, 8, 15, 16].iter().map(|&cur| { player.state = PlayerState::BuildPlacing(cur, 45); player.sprite_cell().0 }).collect();
		assert_eq!(frames, vec![0, 0, 1, 1, 0]);
		for cur in [1, 20, 60]{
			player.state = PlayerState::ButtonPressing(cur, 75);
			assert_eq!(player.sprite_cell().0, 0, "pressing never shows the sparkle frame");
		}
	}

	#[test]
	fn running_steps_through_the_walk_cycle(){
		let mut game = {
			let mut battle = BattleContext::new(DeviceId::Keyboard);
			battle.state = BattleState::Live;
			GameObject{ phase: GameContext::Battle(battle), player: Some(Player{device: DeviceId::Keyboard}), debug: DebugSettings::default() }
		};
		let mut input = InputManager::new();
		let mut sound = SoundManager::new();
		input.input_for_test(DeviceId::Keyboard).dpad_left = true;
		let mut columns = Vec::new();
		for _ in 0..(HERO_WALK_FRAME_TICKS * 4){
			BattleContext::handle_tick(&mut game, &input, &mut sound);
			let GameContext::Battle(battle) = &game.phase else { panic!() };
			columns.push(battle.players[0].sprite_cell().0);
		}
		let GameContext::Battle(battle) = &game.phase else { panic!() };
		assert_eq!(battle.players[0].snapped_facing_vector, Direction::West);
		for frame in 0..WALK_FRAMES{
			assert!(columns.contains(&frame), "walk frame {} never shown: {:?}", frame, columns);
		}
	}
}

#[cfg(test)]
mod sound_tests {
	use super::*;
	use crate::game_context::Player;

	/// A round in progress: keyboard player on tile (10, 0) facing east, with `ability` in primary
	fn new_game(ability: Ability) -> (GameObject, InputManager, SoundManager){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.state = BattleState::Live;
		battle.button.state = ButtonState::Inactive{ticks_left: 100_000};
		battle.spawn_cooldown = 100_000;
		battle.players[0].game_coord = GridCoord{x: 10, y: 0}.center();
		battle.players[0].snapped_facing_vector = Direction::East;
		battle.players[0].ability_primary = ability;
		let game = GameObject{ phase: GameContext::Battle(battle), player: Some(Player{device: DeviceId::Keyboard}), debug: DebugSettings::default() };
		(game, InputManager::new(), SoundManager::new())
	}

	fn battle(game: &mut GameObject) -> &mut BattleContext{
		let GameContext::Battle(battle) = &mut game.phase else { panic!("not in battle") };
		battle
	}

	/// Hold the primary button for `ticks`, then let go for a tick. Returns the sounds played.
	fn hold(game: &mut GameObject, input: &mut InputManager, sound: &mut SoundManager, ticks: u32) -> Vec<Sfx>{
		sound.effects.played.clear();
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		for _ in 0..ticks{
			BattleContext::handle_tick(game, input, sound);
		}
		input.input_for_test(DeviceId::Keyboard).btn_down = false;
		BattleContext::handle_tick(game, input, sound);
		sound.effects.played.clone()
	}

	fn east_edge() -> (GameCoord, GameCoord){
		let tile = GridCoord{x: 10, y: 0};
		(tile.top_right(), tile.bottom_right())
	}

	#[test]
	fn building_sounds_for_a_new_wall_then_for_each_upgrade_and_not_at_the_top_tier(){
		let (mut game, mut input, mut sound) = new_game(Build);
		let bar = tuning::seconds(tuning::BUILD_SECONDS);
		assert_eq!(hold(&mut game, &mut input, &mut sound, bar), vec![Sfx::Build]);
		assert_eq!(hold(&mut game, &mut input, &mut sound, bar), vec![Sfx::Upgrade]);
		assert_eq!(hold(&mut game, &mut input, &mut sound, bar), vec![Sfx::Upgrade]);
		assert_eq!(hold(&mut game, &mut input, &mut sound, bar), vec![], "nothing to upgrade at tier 3");
	}

	#[test]
	fn repairing_sounds_for_patching_then_for_window_and_door(){
		let (mut game, mut input, mut sound) = new_game(Repair);
		let mut wall = WallSegment::new(east_edge());
		wall.health.0 = 50;
		battle(&mut game).walls.push(wall);
		let bar = tuning::seconds(tuning::REPAIR_SECONDS);
		assert_eq!(hold(&mut game, &mut input, &mut sound, bar), vec![Sfx::Repair], "patching the damage");
		assert_eq!(hold(&mut game, &mut input, &mut sound, bar), vec![Sfx::Window], "full health: wall to window");
		assert_eq!(hold(&mut game, &mut input, &mut sound, bar), vec![Sfx::Door], "window to door");
		assert_eq!(hold(&mut game, &mut input, &mut sound, bar), vec![Sfx::Window], "door back to window");
	}

	#[test]
	fn healing_a_teammate_and_planting_a_ward_sound_different(){
		let (mut game, mut input, mut sound) = new_game(Heal);
		let bar = tuning::seconds(tuning::HEAL_SECONDS);
		assert_eq!(hold(&mut game, &mut input, &mut sound, bar), vec![Sfx::Ward], "nobody hurt: a ward");
		let mut hurt = BattlePlayerContext::new(DeviceId::Gamepad(1), 1);
		hurt.game_coord = GridCoord{x: 9, y: 0}.center();
		hurt.health.0 = 40;
		battle(&mut game).players.push(hurt);
		assert_eq!(hold(&mut game, &mut input, &mut sound, bar), vec![Sfx::Heal]);
	}

	#[test]
	fn learning_an_ability_from_a_tile_sounds_once_it_is_learned(){
		let (mut game, mut input, mut sound) = new_game(Blank);
		let plot = battle(&mut game).ability_plots[0].clone();
		battle(&mut game).players[0].game_coord = plot.pos.center();
		let learning = battle(&mut game).get_learning_time();
		assert_eq!(hold(&mut game, &mut input, &mut sound, learning - 5), vec![], "let go too early: not learned");
		//held well past the bar, which starts re-learning the same ability: still only one sound
		assert_eq!(hold(&mut game, &mut input, &mut sound, learning * 3), vec![Sfx::Learn]);
		assert_eq!(battle(&mut game).players[0].ability_primary, plot.ability);
	}

	#[test]
	fn the_learning_bar_takes_exactly_the_learning_time_with_either_button(){
		for secondary in [false, true]{
			let (mut game, mut input, mut sound) = new_game(Blank);
			let plot = battle(&mut game).ability_plots[0].clone();
			battle(&mut game).players[0].game_coord = plot.pos.center();
			let learning = battle(&mut game).get_learning_time();
			let keys = input.input_for_test(DeviceId::Keyboard);
			if secondary { keys.btn_right = true; } else { keys.btn_down = true; }
			for _ in 0..learning - 1{
				BattleContext::handle_tick(&mut game, &input, &mut sound);
			}
			let learned = |game: &mut GameObject| if secondary { battle(game).players[0].ability_secondary } else { battle(game).players[0].ability_primary };
			assert_eq!(learned(&mut game), Blank, "not yet, one tick short");
			BattleContext::handle_tick(&mut game, &input, &mut sound);
			assert_eq!(learned(&mut game), plot.ability, "learned on tick {}", learning);
		}
	}

	#[test]
	fn the_button_sounds_an_alarm_when_it_activates_and_a_bell_when_pressed(){
		let (mut game, mut input, mut sound) = new_game(ButtonPress);
		battle(&mut game).players[0].game_coord = GridCoord{x: 1, y: 0}.center();
		battle(&mut game).button.state = ButtonState::Inactive{ticks_left: 3};
		let input_idle = InputManager::new();
		for _ in 0..10{
			BattleContext::handle_tick(&mut game, &input_idle, &mut sound);
		}
		assert_eq!(sound.effects.played, vec![Sfx::ButtonAlarm], "one alarm as it activates");
		assert_eq!(hold(&mut game, &mut input, &mut sound, tuning::seconds(tuning::PRESS_SECONDS)), vec![Sfx::ButtonPress]);
		//pressing an inactive button does nothing, so it makes no sound
		assert_eq!(hold(&mut game, &mut input, &mut sound, tuning::seconds(tuning::PRESS_SECONDS)), vec![]);
	}

	#[test]
	fn the_first_press_that_starts_the_round_rings_too(){
		let (mut game, mut input, mut sound) = new_game(ButtonPress);
		battle(&mut game).players[0].game_coord = GridCoord{x: 1, y: 0}.center();
		battle(&mut game).button.state = ButtonState::NeverPressed;
		assert_eq!(hold(&mut game, &mut input, &mut sound, tuning::seconds(tuning::PRESS_SECONDS)), vec![Sfx::ButtonPress]);
		assert!(!battle(&mut game).in_setup());
	}

	#[test]
	fn releasing_the_bow_fwips_even_with_nothing_to_hit(){
		let (mut game, mut input, mut sound) = new_game(RangeAttack);
		assert_eq!(hold(&mut game, &mut input, &mut sound, 5), vec![Sfx::Bow]);
	}

	#[test]
	fn a_horde_attacking_at_once_makes_spaced_out_growls_not_one_per_zombie(){
		let (mut game, input, mut sound) = new_game(Blank);
		battle(&mut game).players[0].game_coord = GridCoord{x: 0, y: 5}.center();
		//staggered, so some zombie attacks every 3 ticks
		for n in 0..10{
			let mut zombie = Enemy::new(GridCoord{x: 0, y: 5}.center());
			zombie.behavior = EnemyBehavior::Waiting(1_000_000);
			zombie.attack_cooldown = n * 3;
			battle(&mut game).enemies.push(zombie);
		}
		battle(&mut game).players[0].health = (1_000_000, 1_000_000);
		for _ in 0..TICK_RATE * 3{
			BattleContext::handle_tick(&mut game, &input, &mut sound);
		}
		let growls = sound.effects.played.iter().filter(|&&s| s == Sfx::ZombieAttack).count();
		//attacks land on 30 different ticks; the gap keeps that to one growl per 0.3 s
		let most = (3.0 / ZOMBIE_SOUND_GAP_SECONDS) as usize + 1;
		assert!(growls >= most - 2 && growls <= most, "{} growls, expected about {}", growls, most);
	}
}
