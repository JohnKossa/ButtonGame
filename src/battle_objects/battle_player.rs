use sdl2::render::{Texture, WindowCanvas};
use sdl2::rect::{Point, Rect};
use sdl2::pixels::Color;
use crate::battle_objects::buildables::{edge_rect, WallSegment};
use crate::battle_objects::coordinates::{Direction, GameCoord, GridCoord};
use crate::input::DeviceId;
use crate::tuning;
use crate::screens::battle::{ActionButton, BattleContext, BattleRenderable};
use crate::utils::collisions::line_to_square_intersect;
use crate::utils::render_utils::render_progress_bar;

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

	fn display_corners(&self, width: u32, scale_factor: f32, center_point: GameCoord, window_dimensions:(u32, u32)) -> (Point, Point, Point, Point){
		let top_left = GameCoord{x: self.game_coord.x - width as i32/2, y: self.game_coord.y - width as i32/2};
		let top_right = GameCoord{x: self.game_coord.x + width as i32/2, y: self.game_coord.y - width as i32/2};
		let bottom_left = GameCoord{x: self.game_coord.x - width as i32/2, y: self.game_coord.y + width as i32/2};
		let bottom_right = GameCoord{x: self.game_coord.x + width as i32/2, y: self.game_coord.y + width as i32/2};
		(
			top_left.to_display_coord(center_point, scale_factor, window_dimensions),
			top_right.to_display_coord(center_point, scale_factor, window_dimensions),
			bottom_left.to_display_coord(center_point, scale_factor, window_dimensions),
			bottom_right.to_display_coord(center_point, scale_factor, window_dimensions)
		)
	}

	fn edge_coords(&self, width: u32, scale_factor: f32, center_point: GameCoord, window_dimensions: (u32, u32)) -> (Point, Point){
		let corners = self.display_corners(width, scale_factor, center_point, window_dimensions);
		match self.snapped_facing_vector {
			Direction::North => (corners.0, corners.1),
			Direction::South => (corners.2, corners.3),
			Direction::West => (corners.0, corners.2),
			Direction::East => (corners.1, corners.3),
		}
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

impl BattleRenderable for BattlePlayerContext{
	fn render(&self, canvas: &mut WindowCanvas, _background_texture: &Texture, ctx: &BattleContext){
		if !self.is_alive(){
			//dead players are off the field until they respawn
			return;
		}
		let player = self;
		let camera = &ctx.camera_state;
		let canvas_size = canvas.output_size().unwrap();
		let player_rect = Rect::from_center(
			player.game_coord.to_display_coord(
				camera.pos,
				camera.scale,
				canvas.output_size().unwrap()),
			(camera.scale * BattlePlayerContext::width() as f32) as u32,
			(camera.scale * BattlePlayerContext::width() as f32) as u32);
		let player_facing_indicator_points = player.edge_coords(BattlePlayerContext::width(), camera.scale, camera.pos, canvas_size);
		//body colour identifies the player; the progress bar shows what they are doing
		let player_color = player.color();
		canvas.set_draw_color(player_color);
		canvas.fill_rect(player_rect).unwrap();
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
		let mut render_progress = |cur, max| {
			render_progress_bar(
				canvas,
				player_rect.x(),
				player_rect.y(),
				player_rect.width(),
				player_rect.height(),
				(cur as usize, max as usize)
			);
		};
		match player.state {
			PlayerState::Learning(_, cur, max) => {
				render_progress(cur, max);
			},
			PlayerState::Standing => {}
			PlayerState::Running => {}
			PlayerState::MeleeAttacking(cur, max) => {
				render_progress(cur, max);
			}
			PlayerState::RangeTargeting => {}
			PlayerState::RangeAttacking(cur, max) => {
				render_progress(cur, max);
			}
			PlayerState::ButtonPressing(cur, max) => {
				render_progress(cur, max);
			}
			PlayerState::BuildChoosing => {}
			PlayerState::BuildPlacing(cur, max) => {
				render_progress(cur, max);
			}
			PlayerState::Repairing(cur, max) => {
				render_progress(cur, max);
			}
			PlayerState::Healing(cur, max) => {
				render_progress(cur, max);
			}
			PlayerState::Dead(_) => {}
		}
		canvas.set_draw_color(Color::MAGENTA);
		canvas.draw_line(player_facing_indicator_points.0, player_facing_indicator_points.1).unwrap();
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

#[derive(Clone, Copy)]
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