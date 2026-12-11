use sdl2::render::WindowCanvas;
use sdl2::rect::Rect;
use sdl2::pixels::Color;
use crate::battle_objects::buildables::{edge_rect, WallSegment};
use crate::battle_objects::coordinates::{Direction, GameCoord, GridCoord};
use crate::input::DeviceId;
use crate::tuning;
use crate::battle_objects::sprites::{self, Sprites};
use crate::screens::battle::{ActionButton, BattleContext};
use crate::utils::collisions::line_to_square_intersect;

#[derive(Clone, Copy)]
pub struct BattlePlayerContext{
	pub game_coord: GameCoord,
	pub facing_vector: f32,
	pub base_vision_range: u8,
	pub ability_primary: Ability,
	pub ability_secondary: Ability,
	pub snapped_facing_vector: Direction,
	pub state: PlayerState,
	/// The input device that controls this player
	pub device: DeviceId,
	/// (current, max)
	pub health: (u32, u32),
	/// 0..MAX_PLAYERS. Decides spawn point and colour.
	pub slot: usize,
	/// Movement left over from earlier ticks that didn't add up to a whole unit yet, so slow
	/// and diagonal movement isn't lost to rounding
	pub move_remainder: (f32, f32),
	/// Ticks spent moving, for stepping through walk frames
	pub walk_ticks: u32,
}

pub const MAX_PLAYERS: usize = 4;

impl BattlePlayerContext{
	pub fn new(device: DeviceId, slot: usize) -> BattlePlayerContext{
		BattlePlayerContext{
			game_coord: BattlePlayerContext::spawn_point(slot),
			facing_vector: 0.0,
			base_vision_range: 5,
			ability_primary: Ability::Blank,
			ability_secondary: Ability::Blank,
			snapped_facing_vector: Direction::East,
			state: PlayerState::Standing,
			device,
			health: (tuning::PLAYER_MAX_HEALTH, tuning::PLAYER_MAX_HEALTH),
			slot,
			move_remainder: (0.0, 0.0),
			walk_ticks: 0,
		}
	}

	/// Move `speed` world units in the direction of `angle` (facing-angle convention: y up).
	/// Fractions of a unit carry over to the next move instead of being rounded away.
	pub fn step(&mut self, angle: f32, speed: f32){
		let x = self.move_remainder.0 + angle.cos() * speed;
		let y = self.move_remainder.1 - angle.sin() * speed;
		let (whole_x, whole_y) = (x.trunc(), y.trunc());
		self.game_coord.x += whole_x as i32;
		self.game_coord.y += whole_y as i32;
		self.move_remainder = (x - whole_x, y - whole_y);
		self.walk_ticks += 1;
	}

	pub fn is_alive(&self) -> bool{
		!matches!(self.state, PlayerState::Dead(_))
	}

	pub fn has_armor(&self) -> bool{
		matches!(self.ability_primary, Ability::Armor) || matches!(self.ability_secondary, Ability::Armor)
	}

	/// Armor halves damage. At 0 health the player dies and waits to respawn.
	pub fn take_damage(&mut self, amount: u32){
		if !self.is_alive(){
			return;
		}
		let amount = if self.has_armor(){
			(amount as f32 * tuning::ARMOR_DAMAGE_FACTOR) as u32
		}else{
			amount
		};
		self.health.0 = self.health.0.saturating_sub(amount);
		if self.health.0 == 0{
			self.state = PlayerState::Dead(tuning::seconds(tuning::RESPAWN_SECONDS));
		}
	}

	/// Back at the spawn tile with full health, keeping abilities
	pub fn respawn(&mut self){
		self.move_remainder = (0.0, 0.0);
		self.game_coord = BattlePlayerContext::spawn_point(self.slot);
		self.health.0 = self.health.1;
		self.state = PlayerState::Standing;
		self.facing_vector = 0.0;
		self.snapped_facing_vector = Direction::East;
	}

	/// The edge of the player's tile they're facing: where Build places or upgrades a wall
	pub fn build_target(&self) -> (GameCoord, GameCoord){
		let tile = self.game_coord.to_grid_coord();
		match self.snapped_facing_vector{
			Direction::North => (tile.top_left(), tile.top_right()),
			Direction::South => (tile.bottom_left(), tile.bottom_right()),
			Direction::West => (tile.top_left(), tile.bottom_left()),
			Direction::East => (tile.top_right(), tile.bottom_right()),
		}
	}

	/// Tiles a melee swing covers: the tile in front, the tiles either side of it, and the
	/// player's own tile (chasing zombies walk into the player's tile, so it has to be included)
	pub fn melee_tiles(&self) -> [GridCoord; 4]{
		let tile = self.game_coord.to_grid_coord();
		let (fx, fy) = match self.snapped_facing_vector{
			Direction::North => (0, -1),
			Direction::South => (0, 1),
			Direction::East => (1, 0),
			Direction::West => (-1, 0),
		};
		let front = tile.offset((fx, fy));
		//perpendicular to the facing direction
		let (sx, sy) = (fy, fx);
		[tile, front, front.offset((sx, sy)), front.offset((-sx, -sy))]
	}

	/// The tile next to the button where this slot's player spawns
	pub fn spawn_point(slot: usize) -> GameCoord{
		let tile = match slot % MAX_PLAYERS{
			0 => GridCoord{x: 0, y: -1},
			1 => GridCoord{x: 1, y: 0},
			2 => GridCoord{x: 0, y: 1},
			_ => GridCoord{x: -1, y: 0},
		};
		tile.center()
	}

	pub fn color(&self) -> Color{
		match self.slot % MAX_PLAYERS{
			0 => Color::RGB(230, 60, 60),
			1 => Color::RGB(60, 130, 240),
			2 => Color::RGB(60, 200, 90),
			_ => Color::RGB(240, 200, 40),
		}
	}

	/// The outermost points this player can see: the tip and two far corners of their sight cone,
	/// and the four corners of their near-sight block. Matches BattleContext::visible_squares_for
	/// (a cone that widens by one tile per tile of distance, plus the block around them).
	pub fn sight_extent(&self) -> [GameCoord; 7]{
		let reach = self.get_vision_range() as i32 * GridCoord::grid_size();
		let near = self.near_sight_radius() as i32 * GridCoord::grid_size();
		let (fx, fy) = match self.snapped_facing_vector{
			Direction::North => (0, -1),
			Direction::South => (0, 1),
			Direction::East => (1, 0),
			Direction::West => (-1, 0),
		};
		//perpendicular to the facing direction
		let (sx, sy) = (fy, fx);
		let pos = self.game_coord;
		[
			GameCoord{x: pos.x + fx*reach, y: pos.y + fy*reach},
			GameCoord{x: pos.x + fx*reach + sx*reach, y: pos.y + fy*reach + sy*reach},
			GameCoord{x: pos.x + fx*reach - sx*reach, y: pos.y + fy*reach - sy*reach},
			GameCoord{x: pos.x - near, y: pos.y - near},
			GameCoord{x: pos.x + near, y: pos.y - near},
			GameCoord{x: pos.x - near, y: pos.y + near},
			GameCoord{x: pos.x + near, y: pos.y + near},
		]
	}

	pub(crate) const fn width() -> u32{
		16
	}

	pub const fn running_speed() -> f32{
		3.0
	}

	pub fn has_vision(&self) -> bool{
		matches!(self.ability_primary, Ability::Vision) || matches!(self.ability_secondary, Ability::Vision)
	}

	/// How many tiles around them, in every direction, the player always sees (3x3 or 5x5 block)
	pub fn near_sight_radius(&self) -> u8{
		if self.has_vision(){
			tuning::NEAR_SIGHT_RADIUS.1
		}else{
			tuning::NEAR_SIGHT_RADIUS.0
		}
	}

	pub(crate) fn get_vision_range(&self) -> u8{
		match (self.ability_primary, self.ability_secondary) {
			(Ability::Vision, _) => 2*self.base_vision_range,
			(_, Ability::Vision) => 2*self.base_vision_range,
			(_, _) => self.base_vision_range
		}
	}

	pub(crate) fn get_collisions(&self, top_wall: Option<&WallSegment>, right_wall: Option<&WallSegment>, bottom_wall: Option<&WallSegment>, left_wall: Option<&WallSegment>) -> (bool, bool, bool, bool){
		let mut collisions = (false, false, false, false);
		let player_square = ||-> ((i32, i32),u32){
			(self.game_coord.into(), BattlePlayerContext::width())
		};
		if let Some(wall) = top_wall {
			if line_to_square_intersect((wall.endpoints.0.into(), wall.endpoints.1.into()), player_square()){
				collisions.0 = true;
			}
		}
		if let Some(wall) = right_wall {
			if line_to_square_intersect((wall.endpoints.0.into(), wall.endpoints.1.into()), player_square()){
				collisions.1 = true;
			}
		}
		if let Some(wall) = bottom_wall {
			if line_to_square_intersect((wall.endpoints.0.into(), wall.endpoints.1.into()), player_square()){
				collisions.2 = true;
			}
		}
		if let Some(wall) = left_wall {
			if line_to_square_intersect((wall.endpoints.0.into(), wall.endpoints.1.into()), player_square()){
				collisions.3 = true;
			}
		}
		collisions
	}
}

impl BattlePlayerContext{
	/// Which cell of this player's hero sprite sheet to draw now, as (column, row)
	pub fn sprite_cell(&self) -> (u32, u32){
		let facing = sprites::facing_row(self.snapped_facing_vector);
		let looping = |ticks: u32| (ticks / sprites::HERO_ACTION_FRAME_TICKS) % 2;
		match self.state{
			PlayerState::Standing | PlayerState::Learning(_, _, _) | PlayerState::BuildChoosing | PlayerState::Dead(_) =>
				(0, sprites::HERO_STAND_ROW + facing),
			PlayerState::Running =>
				((self.walk_ticks / sprites::HERO_WALK_FRAME_TICKS) % sprites::WALK_FRAMES, sprites::HERO_WALK_ROW + facing),
			PlayerState::MeleeAttacking(cur, max) =>
				((cur * sprites::ATTACK_FRAMES / max.max(1)).min(sprites::ATTACK_FRAMES - 1), sprites::HERO_MELEE_ROW + facing),
			//aiming holds the drawn bow; after release, the loosed string then the lowered bow
			PlayerState::RangeTargeting => (0, sprites::HERO_RANGED_ROW + facing),
			PlayerState::RangeAttacking(cur, max) =>
				(if cur < max / 3 { 1 } else { 2 }, sprites::HERO_RANGED_ROW + facing),
			PlayerState::BuildPlacing(cur, _) => (looping(cur), sprites::HERO_BUILD_ROW + facing),
			PlayerState::Repairing(cur, _) => (looping(cur), sprites::HERO_REPAIR_ROW + facing),
			PlayerState::Healing(cur, _) => (looping(cur), sprites::HERO_HEAL_ROW + facing),
			//pressing the button reuses heal's hands-out pose, without the sparkles
			PlayerState::ButtonPressing(_, _) => (0, sprites::HERO_HEAL_ROW + facing),
		}
	}

	/// Draw this player's hero sprite. Its feet sit on the player's body square, so the sprite
	/// stands in the player's tile and pokes up into the one above.
	pub fn render_sprite(&self, canvas: &mut WindowCanvas, ctx: &BattleContext, sprites: &Sprites){
		if !self.is_alive(){
			//dead players are off the field until they respawn
			return;
		}
		let camera = &ctx.camera_state;
		let (column, row) = self.sprite_cell();
		let source = Rect::new((column * sprites::CELL_WIDTH) as i32, (row * sprites::CELL_HEIGHT) as i32, sprites::CELL_WIDTH, sprites::CELL_HEIGHT);
		let screen = self.sprite_top_left().to_display_coord(camera.pos, camera.scale, canvas.output_size().unwrap());
		let destination = Rect::new(screen.x, screen.y, (sprites::CELL_WIDTH as f32 * camera.scale).round() as u32, (sprites::CELL_HEIGHT as f32 * camera.scale).round() as u32);
		canvas.copy(sprites.hero(self.slot), Some(source), Some(destination)).unwrap();
	}

	/// World position of the top-left corner of the player's sprite
	fn sprite_top_left(&self) -> GameCoord{
		let half_body = BattlePlayerContext::width() as i32 / 2;
		GameCoord{x: self.game_coord.x - half_body, y: self.game_coord.y + half_body - sprites::CELL_HEIGHT as i32}
	}

	/// Things drawn over the characters: the edge being built on or repaired, the melee swing
	/// flash, and a progress bar above the head for anything with a bar
	pub fn render_effects(&self, canvas: &mut WindowCanvas, ctx: &BattleContext){
		if !self.is_alive(){
			return;
		}
		let player = self;
		let camera = &ctx.camera_state;
		let canvas_size = canvas.output_size().unwrap();
		let player_color = player.color();
		//while building or repairing, outline the edge being worked on
		if matches!(player.state, PlayerState::BuildPlacing(_, _) | PlayerState::Repairing(_, _)){
			let (start, end) = player.build_target();
			let rect = edge_rect(
				start.to_display_coord(camera.pos, camera.scale, canvas_size),
				end.to_display_coord(camera.pos, camera.scale, canvas_size),
				(camera.scale * 9.0) as u32,
			);
			canvas.set_draw_color(player_color);
			canvas.draw_rect(rect).unwrap();
		}
		//flash the swing's tiles (not the player's own) just after a melee attack
		if let PlayerState::MeleeAttacking(cur, _) = player.state{
			if cur < tuning::MELEE_FLASH_TICKS{
				canvas.set_draw_color(player_color);
				for tile in &player.melee_tiles()[1..]{
					let tile_rect = Rect::from_center(
						tile.center().to_display_coord(camera.pos, camera.scale, canvas_size),
						(camera.scale * GridCoord::grid_size() as f32) as u32,
						(camera.scale * GridCoord::grid_size() as f32) as u32,
					);
					canvas.draw_rect(tile_rect).unwrap();
				}
			}
		}
		let progress = match player.state{
			PlayerState::Learning(_, cur, max) | PlayerState::ButtonPressing(cur, max)
			| PlayerState::BuildPlacing(cur, max) | PlayerState::Repairing(cur, max) | PlayerState::Healing(cur, max) => Some((cur, max)),
			_ => None,
		};
		if let Some((cur, max)) = progress{
			//a thin bar just above the head
			let top_left = self.sprite_top_left();
			let bar_origin = GameCoord{x: top_left.x, y: top_left.y - 4};
			let origin = bar_origin.to_display_coord(camera.pos, camera.scale, canvas_size);
			let width = (sprites::CELL_WIDTH as f32 * camera.scale).round() as u32;
			let height = (3.0 * camera.scale).round().max(2.0) as u32;
			canvas.set_draw_color(Color::RGB(30, 30, 30));
			canvas.fill_rect(Rect::new(origin.x, origin.y, width, height)).unwrap();
			let filled = (width as f32 * cur as f32 / max.max(1) as f32).min(width as f32) as u32;
			canvas.set_draw_color(Color::WHITE);
			canvas.fill_rect(Rect::new(origin.x, origin.y, filled, height)).unwrap();
		}
	}
}

#[derive(Debug, Clone, Copy)]
pub enum PlayerState{
	Standing,
	Running,
	Learning(ActionButton, u32, u32),
	MeleeAttacking(u32, u32),
	RangeTargeting,
	RangeAttacking(u32, u32),
	ButtonPressing(u32, u32),
	BuildChoosing,
	BuildPlacing(u32, u32),
	Repairing(u32, u32),
	Healing(u32, u32),
	/// Ticks until respawn
	Dead(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ability{
	Blank,
	MeleeAttack,
	Armor,
	RangeAttack,
	Vision,
	Build,
	Repair,
	ButtonPress,
	Heal
}

impl Ability{
	/// Every ability that has an icon (all of them except Blank)
	pub const ALL: [Ability; 8] = [
		Ability::MeleeAttack, Ability::Armor, Ability::RangeAttack, Ability::Vision,
		Ability::Build, Ability::Repair, Ability::ButtonPress, Ability::Heal,
	];

	/// Name of this ability's icon in assets/images/abilities (without ".png")
	pub fn icon_name(&self) -> Option<&'static str>{
		match self{
			Ability::Blank => None,
			Ability::MeleeAttack => Some("melee"),
			Ability::Armor => Some("armor"),
			Ability::RangeAttack => Some("ranged"),
			Ability::Vision => Some("vision"),
			Ability::Build => Some("build"),
			Ability::Repair => Some("repair"),
			Ability::ButtonPress => Some("press"),
			Ability::Heal => Some("heal"),
		}
	}

	pub fn icon_path(&self) -> Option<String>{
		self.icon_name().map(|name| format!("assets/images/abilities/{}.png", name))
	}

	pub fn get_hud_text(&self) -> String{
		match self{
			Ability::Blank => String::from(""),
			Ability::MeleeAttack => String::from("Melee Attack"),
			Ability::Armor => String::from("Armor"),
			Ability::RangeAttack => String::from("Range Attack"),
			Ability::Vision => String::from("Vision"),
			Ability::Build => String::from("Build"),
			Ability::Repair => String::from("Repair"),
			Ability::ButtonPress => String::from("Press Button"),
			Ability::Heal => String::from("Heal"),
		}
	}
}