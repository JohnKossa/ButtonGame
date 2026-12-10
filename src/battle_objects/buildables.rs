use sdl2::pixels::Color;
use crate::battle_objects::coordinates::{GameCoord, GridCoord};
use crate::screens::battle::BattleRenderable;

/// What a wall segment lets through. Changing the variant never changes
/// the segment's tier or health (see DESIGN.md, "Wall segments").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallVariant{
	Wall,
	Window,
	Door,
}

impl WallVariant{
	pub fn blocks_players(&self) -> bool{
		match self{
			WallVariant::Wall | WallVariant::Window => true,
			WallVariant::Door => false,
		}
	}

	pub fn blocks_zombies(&self) -> bool{
		true
	}

	/// Blocks vision rays and ranged targeting rays
	pub fn blocks_sight(&self) -> bool{
		match self{
			WallVariant::Wall | WallVariant::Door => true,
			WallVariant::Window => false,
		}
	}
}

#[derive(Clone, Copy)]
pub struct WallSegment{
	//walls are corner-aligned. To convert them to game coordinates, default to the top left
	pub endpoints: (GameCoord, GameCoord),
	pub tier: u8, // 1..=3
	pub health: (usize, usize), // (current, max)
	pub variant: WallVariant,
}

impl WallSegment {
	/// A freshly built tier 1 wall
	pub fn new(endpoints: (GameCoord, GameCoord)) -> WallSegment{
		//TODO per-tier max health is still TBD in DESIGN.md
		WallSegment{ endpoints, tier: 1, health: (100, 100), variant: WallVariant::Wall }
	}

	/// True if this segment sits on the edge between the two grid squares.
	/// This is geometry only; check `variant` for what the segment lets through.
	pub fn is_blocking(&self, first: GridCoord, second: GridCoord) -> bool{
		//if both of my coordinates are coordinates in both grid corners, return true, else false
		let first_grid_coords = vec![first.top_left(), first.top_right(), first.bottom_left(), first.bottom_right()];
		let second_grid_coords = vec![second.top_left(), second.top_right(), second.bottom_left(), second.bottom_right()];
		let mut bordering_first_grid_count: u8 = 0;
		first_grid_coords
				.iter()
				.for_each(|coord| {
					if self.endpoints.0 == *coord || self.endpoints.1 == *coord{
						bordering_first_grid_count+=1;
					}
				});
		let mut bordering_second_grid_count: u8=0;
		second_grid_coords
				.iter()
				.for_each(|coord| {
					if self.endpoints.0 == *coord || self.endpoints.1 == *coord{
						bordering_second_grid_count+=1;
					}
				});
		return bordering_first_grid_count == 2  && bordering_second_grid_count == 2;
	}
}

impl BattleRenderable for WallSegment{
	fn render(&self, canvas: &mut sdl2::render::WindowCanvas, _background_texture: &sdl2::render::Texture, ctx: &crate::screens::battle::BattleContext){
		//set color to green if health is full, red if health is low, yellow if health is in between
		let camera_coord = ctx.camera_state.pos;
		let camera_scale = ctx.camera_state.scale;
		let canvas_size = canvas.output_size().unwrap();
		let draw_color = match self.health.0 as f32 / self.health.1 as f32{
			x if x<=0.25 => Color::RED,
			x if x<=0.75 => Color::YELLOW,
			_ => Color::GREEN,
		};
		let start = self.endpoints.0.to_display_coord(camera_coord, camera_scale, canvas_size);
		let end = self.endpoints.1.to_display_coord(camera_coord, camera_scale, canvas_size);
		canvas.set_draw_color(draw_color);
		canvas.draw_line(start, end).unwrap();

		//mark windows and doors by recolouring the middle third of the segment
		let marker_color = match self.variant{
			WallVariant::Wall => None,
			WallVariant::Window => Some(Color::CYAN),
			WallVariant::Door => Some(Color::RGB(139, 69, 19)),
		};
		if let Some(color) = marker_color{
			let (dx, dy) = (end.x - start.x, end.y - start.y);
			canvas.set_draw_color(color);
			canvas.draw_line(
				sdl2::rect::Point::new(start.x + dx/3, start.y + dy/3),
				sdl2::rect::Point::new(start.x + 2*dx/3, start.y + 2*dy/3)
			).unwrap();
		}
	}
}
