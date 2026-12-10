use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::ttf::Sdl2TtfContext;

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

/// For a w x h rectangle with corners of radius `radius`, how far each pixel row is inset from
/// the left and right edges. Rows near the top and bottom follow a quarter circle.
pub fn rounded_row_insets(width: u32, height: u32, radius: u32) -> Vec<u32>{
	let r = radius.min(height / 2).min(width / 2) as f32;
	(0..height).map(|row| {
		//distance from the row's centre line to the corner circles' centre, vertically
		let from_top = r - (row as f32 + 0.5);
		let from_bottom = (row as f32 + 0.5) - (height as f32 - r);
		let dy = from_top.max(from_bottom);
		if dy <= 0.0{
			0
		}else{
			(r - (r * r - dy * dy).max(0.0).sqrt()).round() as u32
		}
	}).collect()
}

/// Fill a rectangle with rounded corners. With `fill_width`, only that many pixels from the left
/// are filled, still clipped to the rounded shape (for a partly full bar).
pub fn fill_rounded_rect(canvas: &mut sdl2::render::WindowCanvas, rect: Rect, radius: u32, fill_width: Option<u32>){
	let rows: Vec<Rect> = rounded_row_insets(rect.width(), rect.height(), radius).iter().enumerate()
		.filter_map(|(row, &inset)| {
			let start = rect.x() + inset as i32;
			let mut end = rect.x() + rect.width() as i32 - inset as i32;
			if let Some(fill) = fill_width{
				end = end.min(rect.x() + fill as i32);
			}
			(end > start).then(|| Rect::new(start, rect.y() + row as i32, (end - start) as u32, 1))
		})
		.collect();
	if !rows.is_empty(){
		canvas.fill_rects(&rows).unwrap();
	}
}

#[cfg(test)]
mod tests{
	use super::*;

	#[test]
	fn rounded_rows_are_inset_at_the_corners_and_full_in_the_middle(){
		let insets = rounded_row_insets(100, 30, 8);
		assert_eq!(insets.len(), 30);
		assert!(insets[0] >= 4, "top row is well inset: {}", insets[0]);
		assert!(insets[0] > insets[3] && insets[3] > insets[7], "the curve flattens out: {:?}", &insets[..8]);
		assert!(insets[8..22].iter().all(|&inset| inset == 0), "straight sides: {:?}", insets);
		let mut reversed = insets.clone();
		reversed.reverse();
		assert_eq!(insets, reversed, "top and bottom corners match");
	}

	#[test]
	fn the_radius_never_exceeds_half_the_height(){
		let insets = rounded_row_insets(100, 10, 50);
		assert!(insets.iter().all(|&inset| inset <= 5));
	}
}
