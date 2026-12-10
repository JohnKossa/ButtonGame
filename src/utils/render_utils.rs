use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::ttf::Sdl2TtfContext;

pub fn render_progress_bar(canvas: &mut sdl2::render::WindowCanvas, x: i32, y: i32, width: u32, height: u32, progress: (usize, usize)){
	let progress_pct = progress.0 as f32 / progress.1 as f32;
	let progress_pixels = (height as f32 * progress_pct) as u32;
	let progress_rectangle = Rect::new(
		x,
		y + height as i32 - progress_pixels as i32,
		width,
		progress_pixels
	);
	canvas.set_draw_color(Color::WHITE);
	canvas.fill_rect(progress_rectangle).unwrap();
}

pub fn render_text(canvas: &mut sdl2::render::WindowCanvas, ttf_context: &Sdl2TtfContext, text: &str, font_size: u16, color: Color, target: Rect){
	//The_Frontman.ttf has blank digits and no ':' or '!', so use towerruins for now
	let font = ttf_context.load_font("assets/fonts/towerruins.ttf", font_size).unwrap();
	let surface = font.render(text)
		.blended(color)
		.unwrap();
	let texture_creator = canvas.texture_creator();
	let texture = texture_creator.create_texture_from_surface(&surface).unwrap();
	canvas.copy(&texture, None, Some(target)).expect("Couldn't write start screen text.");
}
/// The window height the game's layout was designed at. Everything scales relative to it,
/// so a bigger window shows the same view, just larger.
pub const REFERENCE_HEIGHT: f32 = 720.0;

/// How much to scale on-screen sizes (HUD, text, world zoom) for a window of this size
pub fn ui_scale(canvas_size: (u32, u32)) -> f32{
	canvas_size.1.max(1) as f32 / REFERENCE_HEIGHT
}
