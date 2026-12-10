use sdl2::rect::Rect;
use sdl2::render::WindowCanvas;
use crate::battle_objects::buildables::WallSegment;
use crate::battle_objects::coordinates::{Direction, GameCoord, GridCoord};
use crate::screens::battle::BattleContext;
use crate::utils::collisions::line_to_square_intersect;
use crate::battle_objects::sprites::{self, Sprites};

#[derive(Clone)]
pub struct Enemy{
	pub pos: GameCoord,
	pub snapped_facing_vector: Direction,
	pub health: (u32, u32),
	pub behavior: EnemyBehavior,
	/// Ticks until this zombie can attack again
	pub attack_cooldown: u32,
	/// Moved this tick (drives the walk animation)
	pub moving: bool,
	/// Ticks spent walking, for stepping through walk frames
	pub walk_ticks: u32,
	/// Ticks left in the current attack animation (0 when not attacking)
	pub attack_anim: u32,
}

impl Enemy {
	pub fn new(pos: GameCoord) -> Enemy{
		Enemy{
			pos, snapped_facing_vector: Direction::South, health: (100, 100), behavior: EnemyBehavior::Idle, attack_cooldown: 0,
			moving: false, walk_ticks: 0, attack_anim: 0,
		}
	}

	pub fn speed() -> f32 {
		1.5
	}

	/// Called after a step towards `target`: face that way and advance the walk animation
	pub fn walked_towards(&mut self, target: GameCoord){
		self.face_towards(target);
		self.moving = true;
		self.walk_ticks += 1;
	}

	/// Called when an attack lands on something at `target`: face it and play the attack
	pub fn start_attack(&mut self, target: GameCoord){
		self.face_towards(target);
		self.attack_anim = sprites::ZOMBIE_ATTACK_TICKS;
	}

	/// Turn to whichever of the four directions points most towards `target`
	pub fn face_towards(&mut self, target: GameCoord){
		let (dx, dy) = (target.x - self.pos.x, target.y - self.pos.y);
		if dx == 0 && dy == 0{
			return;
		}
		//game coordinates have y pointing down
		self.snapped_facing_vector = if dx.abs() >= dy.abs(){
			if dx > 0 { Direction::East } else { Direction::West }
		}else if dy > 0{
			Direction::South
		}else{
			Direction::North
		};
	}

	/// Which cell of the zombie sprite sheet to draw now, as (column, row)
	pub fn sprite_cell(&self) -> (u32, u32){
		let facing_row = sprites::facing_row(self.snapped_facing_vector);
		if self.attack_anim > 0{
			let elapsed = sprites::ZOMBIE_ATTACK_TICKS - self.attack_anim;
			let frame = (elapsed / sprites::ZOMBIE_ATTACK_FRAME_TICKS).min(sprites::ATTACK_FRAMES - 1);
			(frame, sprites::ATTACK_ROW + facing_row)
		}else if self.moving{
			((self.walk_ticks / sprites::ZOMBIE_WALK_FRAME_TICKS) % sprites::WALK_FRAMES, sprites::WALK_ROW + facing_row)
		}else{
			//standing still: the first walk frame is the standing pose
			(0, sprites::WALK_ROW + facing_row)
		}
	}

	/// Draw the zombie's current sprite frame. Its feet sit on the zombie's body square, so the
	/// sprite stands in the zombie's tile and pokes up into the one above.
	pub fn render_sprite(&self, canvas: &mut WindowCanvas, ctx: &BattleContext, sprites: &Sprites){
		let camera = &ctx.camera_state;
		let (column, row) = self.sprite_cell();
		let source = Rect::new((column * sprites::CELL_WIDTH) as i32, (row * sprites::CELL_HEIGHT) as i32, sprites::CELL_WIDTH, sprites::CELL_HEIGHT);
		let half_body = Enemy::width() as i32 / 2;
		let top_left = GameCoord{x: self.pos.x - half_body, y: self.pos.y + half_body - sprites::CELL_HEIGHT as i32};
		let screen = top_left.to_display_coord(camera.pos, camera.scale, canvas.output_size().unwrap());
		let destination = Rect::new(screen.x, screen.y, (sprites::CELL_WIDTH as f32 * camera.scale).round() as u32, (sprites::CELL_HEIGHT as f32 * camera.scale).round() as u32);
		canvas.copy(&sprites.zombie, Some(source), Some(destination)).unwrap();
	}
	pub(crate) const fn width() -> u32 {
		16
	}

	pub fn attack_power() -> u32 {
		12
	}

	pub fn get_collisions(&self, top_wall: Option<&WallSegment>, right_wall: Option<&WallSegment>,
	                      bottom_wall: Option<&WallSegment>, left_wall: Option<&WallSegment>
	) -> (bool, bool, bool, bool){
		let mut collisions = (false, false, false, false);
		let player_square = ||-> ((i32, i32),u32){
			(self.pos.into(), Enemy::width())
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

#[derive(Clone)]
pub enum EnemyBehavior{
	Idle,
	WalkToButton(u32, u32, Vec<GridCoord>), //path to the button
	TargetPlayer(u32, u32, Vec<GridCoord>), //path to the nearest player
	AttackWalls(u32, u32, Vec<GridCoord>),
	/// Couldn't reach a player, the button or any wall: wait this many ticks, then re-plan
	Waiting(u32),
}