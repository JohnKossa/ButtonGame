use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use crate::battle_objects::coordinates::{GameCoord, GridCoord};
use crate::screens::battle::BattleRenderable;
use crate::tuning;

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
		let max = tuning::WALL_TIER_HEALTH[0];
		WallSegment{ endpoints, tier: 1, health: (max, max), variant: WallVariant::Wall }
	}

	/// True if this segment sits on the given edge (endpoints in either order)
	pub fn is_on_edge(&self, edge: (GameCoord, GameCoord)) -> bool{
		self.endpoints == edge || self.endpoints == (edge.1, edge.0)
	}

	pub fn can_upgrade(&self) -> bool{
		self.tier < tuning::MAX_WALL_TIER
	}

	/// Up one tier. Max health rises to the new tier's, and current health rises by the same
	/// amount, so existing damage stays until repaired. Windows and doors stay what they are.
	/// Returns false (and changes nothing) at the top tier.
	pub fn upgrade(&mut self) -> bool{
		if !self.can_upgrade(){
			return false;
		}
		self.tier += 1;
		let new_max = tuning::WALL_TIER_HEALTH[self.tier as usize - 1];
		let gained = new_max - self.health.1;
		self.health = (self.health.0 + gained, new_max);
		true
	}

	pub fn is_damaged(&self) -> bool{
		self.health.0 < self.health.1
	}

	/// One completed Repair. A damaged segment gets health back, up to its tier's max.
	/// At full health it converts instead: wall -> window -> door, and door -> window, so
	/// windows and doors can be toggled but never turned back into a plain wall.
	/// Tier and health are never changed by a conversion.
	pub fn repair(&mut self){
		if self.is_damaged(){
			self.health.0 = (self.health.0 + tuning::REPAIR_AMOUNT).min(self.health.1);
			return;
		}
		self.variant = match self.variant{
			WallVariant::Wall => WallVariant::Window,
			WallVariant::Window => WallVariant::Door,
			WallVariant::Door => WallVariant::Window,
		};
	}

	/// Thickness in world units: thicker walls are higher tiers
	pub fn thickness(&self) -> i32{
		match self.tier{
			1 => 2,
			2 => 4,
			_ => 7,
		}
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

/// Screen rectangle for an axis-aligned edge between two display points, `thickness` pixels thick
pub fn edge_rect(start: Point, end: Point, thickness: u32) -> Rect{
	let thickness = thickness.max(1);
	let half = thickness as i32 / 2;
	let (min_x, max_x) = (start.x.min(end.x), start.x.max(end.x));
	let (min_y, max_y) = (start.y.min(end.y), start.y.max(end.y));
	if start.y == end.y{
		//horizontal: extend by half the thickness at each end so corners join up
		Rect::new(min_x - half, min_y - half, (max_x - min_x) as u32 + thickness, thickness)
	}else{
		Rect::new(min_x - half, min_y - half, thickness, (max_y - min_y) as u32 + thickness)
	}
}

impl BattleRenderable for WallSegment{
	fn render(&self, canvas: &mut sdl2::render::WindowCanvas, _background_texture: &sdl2::render::Texture, ctx: &crate::screens::battle::BattleContext){
		let camera_coord = ctx.camera_state.pos;
		let camera_scale = ctx.camera_state.scale;
		let canvas_size = canvas.output_size().unwrap();
		//colour shows health: green if healthy, yellow if damaged, red if nearly broken
		let draw_color = match self.health.0 as f32 / self.health.1 as f32{
			x if x<=0.25 => Color::RED,
			x if x<=0.75 => Color::YELLOW,
			_ => Color::GREEN,
		};
		//thickness shows tier
		let thickness = (self.thickness() as f32 * camera_scale).round() as u32;
		let start = self.endpoints.0.to_display_coord(camera_coord, camera_scale, canvas_size);
		let end = self.endpoints.1.to_display_coord(camera_coord, camera_scale, canvas_size);
		canvas.set_draw_color(draw_color);
		canvas.fill_rect(edge_rect(start, end, thickness)).unwrap();

		//mark windows and doors by recolouring the middle third of the segment
		let marker_color = match self.variant{
			WallVariant::Wall => None,
			WallVariant::Window => Some(Color::CYAN),
			WallVariant::Door => Some(Color::RGB(139, 69, 19)),
		};
		if let Some(color) = marker_color{
			let (dx, dy) = (end.x - start.x, end.y - start.y);
			let third_start = Point::new(start.x + dx/3, start.y + dy/3);
			let third_end = Point::new(start.x + 2*dx/3, start.y + 2*dy/3);
			canvas.set_draw_color(color);
			canvas.fill_rect(edge_rect(third_start, third_end, thickness)).unwrap();
		}
	}
}
