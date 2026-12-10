use sdl2::pixels::Color;
use sdl2::rect::Rect;
use crate::battle_objects::battle_player::{Ability, BattlePlayerContext, PlayerState};
use crate::battle_objects::ability_icons::AbilityIcons;
use crate::TICK_RATE;
use crate::screens::battle::BattleRenderable;
use crate::utils::render_utils::{fill_rounded_rect, render_text, ui_scale};

/// One player's HUD panel. Panels sit side by side along the top of the screen, one per slot.
pub struct Hud{
	pub health: (usize, usize),
	pub ability_primary: String,
	pub ability_secondary: String,
	/// (primary, secondary), for drawing their icons
	pub abilities: (Ability, Ability),
	pub slot: usize,
	pub color: Color,
	/// Wearing Armor: the health bar gets a gunmetal frame
	pub armored: bool,
	/// Seconds until respawn, while dead
	pub respawn_seconds: Option<u32>,
}

impl Hud{
	const PANEL_WIDTH: i32 = 265;
	const BAR_WIDTH: u32 = 250;
	/// Ability names start this far right of the panel edge, leaving room for the icon
	const TEXT_INDENT: i32 = 50;
	const ICON_SIZE: u32 = 42;
	/// Armor frame: thickness at the reference window height, and colour
	const ARMOR_FRAME: u32 = 4;
	const ARMOR_COLOR: Color = Color::RGB(92, 104, 114);
	/// Health bar corner radius at the reference window height
	const BAR_CORNER_RADIUS: u32 = 9;

	pub fn from_player(player: &BattlePlayerContext) -> Hud{
		Hud{
			health: (player.health.0 as usize, player.health.1 as usize),
			ability_primary: player.ability_primary.get_hud_text(),
			ability_secondary: player.ability_secondary.get_hud_text(),
			abilities: (player.ability_primary, player.ability_secondary),
			slot: player.slot,
			color: player.color(),
			armored: player.has_armor(),
			respawn_seconds: match player.state{
				PlayerState::Dead(ticks_left) => Some((ticks_left + TICK_RATE - 1) / TICK_RATE),
				_ => None,
			},
		}
	}
}

impl BattleRenderable for Hud {
	fn render(&self, canvas: &mut sdl2::render::WindowCanvas, _background_texture: &sdl2::render::Texture, _ctx: &crate::screens::battle::BattleContext) {
		//layout is in pixels at the reference window height, scaled to the actual window
		let ui = ui_scale(canvas.output_size().unwrap());
		let px = |v: i32| (v as f32 * ui) as i32;
		let size = |v: u32| (v as f32 * ui) as u32;
		let font_size = (32.0 * ui) as u16;

		let x = px(10 + self.slot as i32 * Hud::PANEL_WIDTH);
		let bar = Rect::new(x, px(10), size(Hud::BAR_WIDTH), size(30));
		let radius = size(Hud::BAR_CORNER_RADIUS);
		if self.armored{
			//a gunmetal frame round the health bar while wearing Armor, following its rounded corners
			let t = size(Hud::ARMOR_FRAME).max(2);
			canvas.set_draw_color(Hud::ARMOR_COLOR);
			let frame = Rect::new(bar.x() - t as i32, bar.y() - t as i32, bar.width() + 2 * t, bar.height() + 2 * t);
			fill_rounded_rect(canvas, frame, radius + t, None);
		}
		//render a health bar in the player's colour, clipped to the bar's rounded shape
		canvas.set_draw_color(Color::RGB(64, 64, 64));
		fill_rounded_rect(canvas, bar, radius, None);
		let fill_width = ((self.health.0 as f32 / self.health.1 as f32) * bar.width() as f32) as u32;
		canvas.set_draw_color(self.color);
		fill_rounded_rect(canvas, bar, radius, Some(fill_width));

		let ttf_context = sdl2::ttf::init().unwrap();
		if let Some(seconds) = self.respawn_seconds{
			render_text(canvas, &ttf_context, &format!("Respawn {}", seconds), font_size, Color::WHITE, Rect::new(x + px(5), px(12), size(140), size(26)));
		}
		if self.ability_primary.len()>0{
			render_text(canvas, &ttf_context, &self.ability_primary, font_size, Color::WHITE, Rect::new(x + px(Hud::TEXT_INDENT), px(50), size(195), size(50)));
		}

		if self.ability_secondary.len()>0{
			render_text(canvas, &ttf_context, &self.ability_secondary, font_size, Color::WHITE, Rect::new(x + px(Hud::TEXT_INDENT), px(110), size(195), size(50)));
		}
	}
}

impl Hud{
	/// Each ability's icon to the left of its name
	pub fn render_icons(&self, canvas: &mut sdl2::render::WindowCanvas, icons: &AbilityIcons){
		let ui = ui_scale(canvas.output_size().unwrap());
		let px = |v: i32| (v as f32 * ui) as i32;
		let icon_size = (Hud::ICON_SIZE as f32 * ui) as u32;
		let x = px(10 + self.slot as i32 * Hud::PANEL_WIDTH);
		for (ability, top) in [(self.abilities.0, 54), (self.abilities.1, 114)]{
			if let Some(icon) = icons.get(ability){
				canvas.copy(icon, None, Some(Rect::new(x, px(top), icon_size, icon_size))).unwrap();
			}
		}
	}
}

#[cfg(test)]
mod tests{
	use super::*;
	use crate::input::DeviceId;

	#[test]
	fn the_armor_frame_shows_with_armor_in_either_slot(){
		let mut player = BattlePlayerContext::new(DeviceId::Keyboard, 0);
		assert!(!Hud::from_player(&player).armored);
		player.ability_primary = Ability::Armor;
		assert!(Hud::from_player(&player).armored);
		player.ability_primary = Ability::Blank;
		player.ability_secondary = Ability::Armor;
		assert!(Hud::from_player(&player).armored);
	}
}
