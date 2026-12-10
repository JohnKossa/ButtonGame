use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::{Texture, WindowCanvas};
use crate::battle_objects::battle_player::Ability;
use crate::battle_objects::coordinates::GridCoord;
use crate::screens::battle::{BattleContext, BattleRenderable};
use crate::battle_objects::ability_icons::AbilityIcons;

#[derive(Clone)]
pub struct AbilityPlot {
	pub(crate) pos: GridCoord,
	pub(crate) ability: Ability
}

impl BattleRenderable for AbilityPlot{
	fn render(&self, canvas: &mut WindowCanvas, _background_texture: &Texture, ctx: &BattleContext){
		let camera_pos = ctx.camera_state.pos;
		let camera_scale = ctx.camera_state.scale;
		let plot_rect = Rect::from_center(
			self.pos.center().to_display_coord(
				camera_pos,
				camera_scale,
				canvas.output_size().unwrap()
			),
			(camera_scale*16.0) as u32,
			(camera_scale*16.0) as u32
		);
		canvas.set_draw_color(Color::RGB(0, 128, 0));
		canvas.fill_rect(plot_rect).unwrap();
	}
}

impl AbilityPlot{
	/// The ability's icon on top of the tile, a little smaller so a green border shows round it
	pub fn render_icon(&self, canvas: &mut WindowCanvas, ctx: &BattleContext, icons: &AbilityIcons){
		let Some(icon) = icons.get(self.ability) else { return };
		let camera = &ctx.camera_state;
		let icon_rect = Rect::from_center(
			self.pos.center().to_display_coord(camera.pos, camera.scale, canvas.output_size().unwrap()),
			(camera.scale * 14.0) as u32,
			(camera.scale * 14.0) as u32
		);
		canvas.copy(icon, None, Some(icon_rect)).unwrap();
	}
}