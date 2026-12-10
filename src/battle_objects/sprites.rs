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

/// Hero sheets have more animations: stand, walk, melee, ranged, build, repair, heal (4 rows each)
pub const HERO_STAND_ROW: u32 = 0;
pub const HERO_WALK_ROW: u32 = 4;
pub const HERO_MELEE_ROW: u32 = 8;
pub const HERO_RANGED_ROW: u32 = 12;
pub const HERO_BUILD_ROW: u32 = 16;
pub const HERO_REPAIR_ROW: u32 = 20;
pub const HERO_HEAL_ROW: u32 = 24;
pub const HERO_ROWS: u32 = 28;
/// Hero animation speed: ticks per walk frame, and per frame of looping actions (build, repair, heal)
pub const HERO_WALK_FRAME_TICKS: u32 = 6;
pub const HERO_ACTION_FRAME_TICKS: u32 = 8;

/// One hero per player slot, in slot order (red, blue, green, yellow)
pub const HERO_SHEETS: [&str; 4] = [
	"assets/sprites/hero_red.png",
	"assets/sprites/hero_blue.png",
	"assets/sprites/hero_green.png",
	"assets/sprites/hero_yellow.png",
];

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
	pub heroes: Vec<Texture<'a>>,
}

impl<'a> Sprites<'a>{
	pub fn load(texture_creator: &'a TextureCreator<WindowContext>) -> Sprites<'a>{
		let load = |path: &str| texture_creator.load_texture(path)
			.unwrap_or_else(|e| panic!("Couldn't load {}: {}", path, e));
		Sprites{
			zombie: load(ZOMBIE_SHEET),
			heroes: HERO_SHEETS.iter().map(|path| load(path)).collect(),
		}
	}

	/// The hero sheet for a player slot
	pub fn hero(&self, slot: usize) -> &Texture<'a>{
		&self.heroes[slot % self.heroes.len()]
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

	#[test]
	fn every_hero_sheet_matches_the_layout(){
		for path in HERO_SHEETS{
			assert_eq!(png_size(path), (COLUMNS * CELL_WIDTH, HERO_ROWS * CELL_HEIGHT), "{}", path);
		}
	}
}
