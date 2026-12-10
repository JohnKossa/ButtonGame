use sdl2::pixels::Color;
use sdl2::rect::Rect;
use crate::battle_objects::battle_player::{BattlePlayerContext, PlayerState};
use crate::TICK_RATE;
use crate::screens::battle::BattleRenderable;
use crate::utils::render_utils::{render_text, ui_scale};

/// One player's HUD panel. Panels sit side by side along the top of the screen, one per slot.
pub struct Hud{
	pub health: (usize, usize),
	pub ability_primary: String,
	pub ability_secondary: String,
	pub slot: usize,
	pub color: Color,
	/// Seconds until respawn, while dead
	pub respawn_seconds: Option<u32>,
}

impl Hud{
	const PANEL_WIDTH: i32 = 265;
	const BAR_WIDTH: u32 = 250;

	pub fn from_player(player: &BattlePlayerContext) -> Hud{
		Hud{
			health: (player.health.0 as usize, player.health.1 as usize),
			ability_primary: player.ability_primary.get_hud_text(),
			ability_secondary: player.ability_secondary.get_hud_text(),
			slot: player.slot,
			color: player.color(),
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
		//render a health bar in the player's colour
		canvas.set_draw_color(Color::RGB(64, 64, 64));
		canvas.fill_rect(Rect::new(x, px(10), size(Hud::BAR_WIDTH), size(30))).unwrap();
		let fill_width = ((self.health.0 as f32 / self.health.1 as f32) * size(Hud::BAR_WIDTH) as f32) as u32;
		canvas.set_draw_color(self.color);
		canvas.fill_rect(Rect::new(x, px(10), fill_width, size(30))).unwrap();

		let ttf_context = sdl2::ttf::init().unwrap();
		if let Some(seconds) = self.respawn_seconds{
			render_text(canvas, &ttf_context, &format!("Respawn {}", seconds), font_size, Color::WHITE, Rect::new(x + px(5), px(12), size(140), size(26)));
		}
		if self.ability_primary.len()>0{
			render_text(canvas, &ttf_context, &self.ability_primary, font_size, Color::WHITE, Rect::new(x, px(50), size(200), size(50)));
		}

		if self.ability_secondary.len()>0{
			render_text(canvas, &ttf_context, &self.ability_secondary, font_size, Color::WHITE, Rect::new(x, px(110), size(200), size(50)));
		}
	}
}
