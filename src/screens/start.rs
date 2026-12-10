use sdl2::pixels::Color;
use sdl2::rect::{Rect};
use sdl2::render::{WindowCanvas, Texture, BlendMode};
use crate::game_context::{GameContext, GameObject, Player};
use crate::input::InputManager;
use crate::screens::battle::BattleContext;
use crate::sound_manager::SoundManager;
use crate::utils::render_utils::{render_text, ui_scale};

#[derive(Clone, Copy)]
pub enum StartScreenState{
	FadeIn(usize, usize),
	Waiting,
	FadeOut(usize, usize)
}

#[derive(Clone, Copy)]
pub struct StartScreenContext{
	pub state: StartScreenState
}

impl StartScreenContext{
	pub fn new() -> StartScreenContext{
		StartScreenContext{
			state: StartScreenState::FadeIn(0,30)
		}
	}

	pub fn handle_tick(game_obj: &mut GameObject, input_manager: &InputManager, _sound_manager: &mut SoundManager){
		let GameContext::StartScreen(start_screen_context) = game_obj.phase else { unreachable!("Game object is not in StartScreen phase") };
		match start_screen_context.state {
			StartScreenState::FadeIn(a, b) if a == b => {
				game_obj.phase = GameContext::StartScreen(StartScreenContext{state: StartScreenState::Waiting})
			},
			StartScreenState::FadeIn(a, b) if a > b => unreachable!("Frame count above maximum"),
			StartScreenState::FadeIn(a,b) => {
				game_obj.phase = GameContext::StartScreen(StartScreenContext{state: StartScreenState::FadeIn(a+1, b)})
			},
			StartScreenState::Waiting => match input_manager.device_pressing_start(){
				// Whoever presses Start on the title screen becomes player 1
				Some(device) => {
					game_obj.player = Some(Player{device});
					game_obj.phase = GameContext::StartScreen(StartScreenContext{state: StartScreenState::FadeOut(0,30)})
				},
				None => (),
			},
			StartScreenState::FadeOut(a,b) if a==b => {
				game_obj.phase = GameContext::Battle(BattleContext::from_game_object(game_obj))
			},
			StartScreenState::FadeOut(a, b) if a > b => unreachable!("Frame count above maximum"),
			StartScreenState::FadeOut(a, b) => {
				game_obj.phase = GameContext::StartScreen(StartScreenContext{state: StartScreenState::FadeOut(a+1,b)})
			}
		}
	}
}

pub fn render_start_screen(canvas: &mut WindowCanvas, background_texture: &Texture, context: &StartScreenContext){
	let (width, height) = canvas.output_size().unwrap();
	canvas.clear();
	canvas.copy(background_texture, None, None).expect("Couldn't draw background texture.");

	let ttf_context = sdl2::ttf::init().unwrap();
	//layout is in pixels at the reference window height, scaled to the actual window
	let ui = ui_scale((width, height));
	let px = |v: i32| (v as f32 * ui) as i32;
	let size = |v: u32| (v as f32 * ui) as u32;
	let font = |v: u16| (v as f32 * ui) as u16;

	render_text(
		canvas,
		&ttf_context,
		"Button Game",
		font(128),
		Color::YELLOW,
		Rect::new(px(50), px(100), (width as f32 *0.8) as u32, (height as f32 *0.25) as u32)
	);

	// Render the text into a surface.
	render_text(
		canvas,
		&ttf_context,
		"Survival",
		font(64),
		Color::YELLOW,
		Rect::new(px(50), px(250), size(400), size(100))
	);

	render_text(
		canvas,
		&ttf_context,
		"Press Start",
		font(64),
		Color::WHITE,
		Rect::new((width / 2) as i32 - px(100), (height / 2) as i32 + px(50), size(200), size(100))
	);

	match context.state{
		StartScreenState::Waiting => (),
		StartScreenState::FadeIn(frame_num, frame_max) =>{
			canvas.set_blend_mode(BlendMode::Blend);
			let opacity: u8 = (255 * (frame_max - frame_num) / frame_max) as u8;
			canvas.set_draw_color((0, 0, 0, opacity));
			canvas.fill_rect(Rect::new(0, 0, width, height)).expect("Failed to draw a rectangle");
			canvas.set_blend_mode(BlendMode::None);//put the blend mode back to normal
		},
		StartScreenState::FadeOut(frame_num, frame_max) =>{
			canvas.set_blend_mode(BlendMode::Blend);
			let opacity: u8 = (255 * frame_num / frame_max) as u8;
			canvas.set_draw_color((255,255,255,opacity));
			canvas.fill_rect(Rect::new(0, 0, width, height)).expect("Failed to draw a rectangle");
			canvas.set_blend_mode(BlendMode::None);//put the blend mode back to normal
		},
	}

	canvas.set_blend_mode(BlendMode::None);//put the blend mode back to normal
	canvas.present();
}