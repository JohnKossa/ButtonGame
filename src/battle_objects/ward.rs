use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::{Texture, WindowCanvas};
use crate::battle_objects::coordinates::GridCoord;
use crate::screens::battle::{BattleContext, BattleRenderable};
use crate::tuning;

/// A ward planted by a healer: the team can see the tiles around it until it fades
#[derive(Clone, Debug, PartialEq)]
pub struct Ward{
	pub pos: GridCoord,
	/// Slot of the player who planted it (each healer has a limit)
	pub owner_slot: usize,
	pub ticks_left: u32,
	pub color: Color,
}

impl Ward{
	pub fn new(pos: GridCoord, owner_slot: usize, color: Color) -> Ward{
		Ward{ pos, owner_slot, ticks_left: tuning::seconds(tuning::WARD_SECONDS), color }
	}

	/// Count down. Returns false once the ward has faded and should be removed.
	pub fn update(&mut self) -> bool{
		self.ticks_left = self.ticks_left.saturating_sub(1);
		self.ticks_left > 0
	}

	pub fn is_fading(&self) -> bool{
		self.ticks_left <= tuning::seconds(tuning::WARD_WARNING_SECONDS)
	}
}

impl BattleRenderable for Ward{
	fn render(&self, canvas: &mut WindowCanvas, _background_texture: &Texture, ctx: &BattleContext){
		//blink about twice a second while fading
		if self.is_fading() && (self.ticks_left / 8) % 2 == 0{
			return;
		}
		let camera = &ctx.camera_state;
		let centre = self.pos.center().to_display_coord(camera.pos, camera.scale, canvas.output_size().unwrap());
		//a small diamond in the planter's colour
		let r = (camera.scale * 6.0) as i32;
		let points = [
			Point::new(centre.x, centre.y - r),
			Point::new(centre.x + r, centre.y),
			Point::new(centre.x, centre.y + r),
			Point::new(centre.x - r, centre.y),
			Point::new(centre.x, centre.y - r),
		];
		canvas.set_draw_color(self.color);
		canvas.draw_lines(&points[..]).unwrap();
		let dot = (camera.scale * 3.0).max(1.0) as u32;
		canvas.fill_rect(Rect::from_center(centre, dot, dot)).unwrap();
	}
}
