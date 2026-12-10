use sdl2::pixels::Color;
use sdl2::rect::Rect;
use crate::battle_objects::battle_player::BattlePlayerContext;
use crate::screens::battle::BattleRenderable;
use crate::utils::render_utils::render_text;

/// One player's HUD panel. Panels sit side by side along the top of the screen, one per slot.
pub struct Hud{
	pub health: (usize, usize),
	pub ability_primary: String,
	pub ability_secondary: String,
	pub slot: usize,
	pub color: Color,
}

impl Hud{
	const PANEL_WIDTH: i32 = 265;
	const BAR_WIDTH: u32 = 250;

	pub fn from_player(player: &BattlePlayerContext) -> Hud{
		Hud{
			health: (100,100),
			ability_primary: player.ability_primary.get_hud_text(),
			ability_secondary: player.ability_secondary.get_hud_text(),
			slot: player.slot,
			color: player.color(),
		}
	}
}

impl BattleRenderable for Hud {
	fn render(&self, canvas: &mut sdl2::render::WindowCanvas, _background_texture: &sdl2::render::Texture, _ctx: &crate::screens::battle::BattleContext) {
		let x = 10 + self.slot as i32 * Hud::PANEL_WIDTH;
		//render a health bar in the player's colour
		canvas.set_draw_color(Color::RGB(64, 64, 64));
		canvas.fill_rect(Rect::new(x, 10, Hud::BAR_WIDTH, 30)).unwrap();
		let fill_width = ((self.health.0 as f32 / self.health.1 as f32) * Hud::BAR_WIDTH as f32) as u32;
		canvas.set_draw_color(self.color);
		canvas.fill_rect(Rect::new(x, 10, fill_width, 30)).unwrap();

		let ttf_context = sdl2::ttf::init().unwrap();
		if self.ability_primary.len()>0{
			render_text(canvas, &ttf_context, &self.ability_primary, 32, Color::WHITE, Rect::new(x, 50, 200, 50));
		}

		if self.ability_secondary.len()>0{
			render_text(canvas, &ttf_context, &self.ability_secondary, 32, Color::WHITE, Rect::new(x, 110, 200, 50));
		}
	}
}
