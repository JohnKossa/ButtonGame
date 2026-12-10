use sdl2::pixels::Color;
use sdl2::render::{Texture, WindowCanvas};
use crate::battle_objects::coordinates::GameCoord;
use crate::screens::battle::{BattleContext, BattleRenderable};
use crate::tuning;

/// An arrow in flight. Purely visual: a ranged shot's damage lands the moment it's fired,
/// and the arrow just shows where it went.
#[derive(Clone, Debug)]
pub struct FriendlyProjectile{
	/// Current position, in world units (kept as floats so slow diagonal flight is smooth)
	pub pos: (f32, f32),
	pub target_pos: GameCoord,
	pub color: Color,
}

impl FriendlyProjectile{
	pub fn new(from: GameCoord, to: GameCoord, color: Color) -> FriendlyProjectile{
		FriendlyProjectile{ pos: (from.x as f32, from.y as f32), target_pos: to, color }
	}

	/// Move towards the target. Returns false once it has arrived and should be removed.
	pub fn update(&mut self) -> bool{
		let (dx, dy) = (self.target_pos.x as f32 - self.pos.0, self.target_pos.y as f32 - self.pos.1);
		let distance = (dx * dx + dy * dy).sqrt();
		if distance <= tuning::ARROW_SPEED{
			return false;
		}
		self.pos.0 += dx / distance * tuning::ARROW_SPEED;
		self.pos.1 += dy / distance * tuning::ARROW_SPEED;
		true
	}
}

impl BattleRenderable for FriendlyProjectile{
	fn render(&self, canvas: &mut WindowCanvas, _background_texture: &Texture, ctx: &BattleContext){
		let camera = &ctx.camera_state;
		let canvas_size = canvas.output_size().unwrap();
		//a short line pointing the way it's flying
		let (dx, dy) = (self.target_pos.x as f32 - self.pos.0, self.target_pos.y as f32 - self.pos.1);
		let distance = (dx * dx + dy * dy).sqrt().max(1.0);
		let length = 8.0;
		let head = GameCoord{x: self.pos.0 as i32, y: self.pos.1 as i32};
		let tail = GameCoord{x: (self.pos.0 - dx / distance * length) as i32, y: (self.pos.1 - dy / distance * length) as i32};
		canvas.set_draw_color(self.color);
		canvas.draw_line(
			tail.to_display_coord(camera.pos, camera.scale, canvas_size),
			head.to_display_coord(camera.pos, camera.scale, canvas_size),
		).unwrap();
	}
}
