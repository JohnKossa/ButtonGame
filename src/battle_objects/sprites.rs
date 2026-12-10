//! Character sprite sheets (made by tools/make_sprites.ps1) and the layout they share.
//!
//! Every sheet is a grid of 16x24 cells. Each row is one animation in one facing, each column a
//! frame. Rows, top to bottom: walk down, up, right, left, then attack down, up, right, left.

use sdl2::image::LoadTexture;
use sdl2::render::{Texture, TextureCreator};
use sdl2::video::WindowContext;
use crate::battle_objects::coordinates::Direction;

pub const CELL_WIDTH: u32 = 16;
pub const CELL_HEIGHT: u32 = 24;
pub const COLUMNS: u32 = 4;

pub const WALK_ROW: u32 = 0;
pub const ATTACK_ROW: u32 = 4;
pub const WALK_FRAMES: u32 = 4;
pub const ATTACK_FRAMES: u32 = 3;
pub const ZOMBIE_ROWS: u32 = 8;

/// Zombie animation speed: ticks per walk frame, ticks per attack frame, and the attack's length
pub const ZOMBIE_WALK_FRAME_TICKS: u32 = 6;
pub const ZOMBIE_ATTACK_FRAME_TICKS: u32 = 4;
pub const ZOMBIE_ATTACK_TICKS: u32 = ZOMBIE_ATTACK_FRAME_TICKS * ATTACK_FRAMES;

pub const ZOMBIE_SHEET: &str = "assets/sprites/zombie.png";

/// Offset of a facing within an animation's block of four rows
pub fn facing_row(facing: Direction) -> u32{
	match facing{
		Direction::South => 0,
		Direction::North => 1,
		Direction::East => 2,
		Direction::West => 3,
	}
}

/// Sprite sheet textures, loaded once at startup
pub struct Sprites<'a>{
	pub zombie: Texture<'a>,
}

impl<'a> Sprites<'a>{
	pub fn load(texture_creator: &'a TextureCreator<WindowContext>) -> Sprites<'a>{
		Sprites{
			zombie: texture_creator.load_texture(ZOMBIE_SHEET)
				.unwrap_or_else(|e| panic!("Couldn't load {}: {}", ZOMBIE_SHEET, e)),
		}
	}
}

#[cfg(test)]
mod tests{
	use super::*;

	/// Width and height from a PNG file's header
	fn png_size(path: &str) -> (u32, u32){
		let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("can't read {}: {}", path, e));
		assert_eq!(&bytes[1..4], b"PNG", "{} isn't a PNG", path);
		let read = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
		(read(16), read(20))
	}

	#[test]
	fn the_zombie_sheet_matches_the_layout(){
		assert_eq!(png_size(ZOMBIE_SHEET), (COLUMNS * CELL_WIDTH, ZOMBIE_ROWS * CELL_HEIGHT));
	}
}
