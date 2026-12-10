use std::collections::{HashMap, HashSet};
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::{Texture, WindowCanvas};

use crate::battle_objects::ability_plots::AbilityPlot;
use crate::battle_objects::battle_player::Ability::{Armor, Blank, Build, ButtonPress, Heal, MeleeAttack, RangeAttack, Repair, Vision};
use crate::battle_objects::battle_player::{Ability, BattlePlayerContext, PlayerState, MAX_PLAYERS};
use crate::battle_objects::buildables::WallSegment;
use crate::battle_objects::button::{Button, ButtonEvent, ButtonState};
use crate::battle_objects::camera::CameraState;
use crate::battle_objects::coordinates::{Direction, GameCoord, GridCoord};
use crate::battle_objects::enemy::{Enemy, EnemyBehavior};
use crate::battle_objects::hud::Hud;
use crate::battle_objects::other_player::OtherPlayer;
use crate::battle_objects::projectiles::FriendlyProjectile;
use crate::game_context::{GameContext, GameObject};
use crate::input::{get_player_intent_vector, DeviceId, InputManager, InputState};
use crate::screens::start::StartScreenContext;
use crate::sound_manager::SoundManager;
use crate::utils::collisions::line_to_line_intersect;
use crate::utils::pathing::path_to;
use crate::utils::render_utils::render_text;
use crate::utils::rng::Rng;
use crate::utils::time_utils::format_ticks;
use crate::tuning;
use crate::TICK_RATE;

#[derive(Clone)]
pub enum BattleState{
	Starting,
	Live,
	Finished
}

/// How long a device has been holding Start during setup
#[derive(Clone, Copy)]
pub struct JoinHold{
	pub ticks: u32,
	/// The hold already joined or removed a player; Start must be released before it counts again
	pub done: bool,
}

#[derive(Clone)]
pub struct BattleContext{
	pub state: BattleState,
	pub players: Vec<BattlePlayerContext>,
	pub join_holds: HashMap<DeviceId, JoinHold>,
	pub round_time: u32, //frame count for the battle context
	/// Ticks since the button was first pressed this round. 0 during setup.
	pub survival_ticks: u32,
	/// How long the previous round lasted, shown during setup after a loss
	pub last_survival_ticks: Option<u32>,
	pub rng: Rng,
	pub camera_state: CameraState,
	pub button: Button,
	pub other_players: Vec<OtherPlayer>,
	pub walls: Vec<WallSegment>,
	pub friendly_projectiles: Vec<FriendlyProjectile>,
	pub enemies: Vec<Enemy>,
	pub ability_plots : Vec<AbilityPlot>
}

impl BattleContext{
	/// Start setup with one player, controlled by the device that pressed Start on the title screen
	pub fn new(player_device: DeviceId) -> BattleContext{
		let mut join_holds = HashMap::new();
		//that device is probably still holding Start; don't let the hold count as a leave
		join_holds.insert(player_device, JoinHold{ticks: 0, done: true});
		BattleContext{
			state: BattleState::Starting,//TODO change this to starting once we have state transitions
			round_time: 0,
			survival_ticks: 0,
			last_survival_ticks: None,
			rng: Rng::from_time(),
			players: vec![BattlePlayerContext::new(player_device, 0)],
			join_holds,
			button: Button::new(),
			camera_state: CameraState::new(),
			walls: Vec::new(),
			other_players: Vec::new(),
			friendly_projectiles: Vec::new(),
			enemies: vec![
				Enemy{ pos: GridCoord {x:10, y:10}.center(), snapped_facing_vector: Direction::North, behavior: EnemyBehavior::Idle, health: (100, 100)},
				Enemy{ pos: GridCoord {x:10, y:-10}.center(), snapped_facing_vector: Direction::North, behavior: EnemyBehavior::Idle, health: (100, 100)},
				Enemy{ pos: GridCoord {x:-10, y:10}.center(), snapped_facing_vector: Direction::North, behavior: EnemyBehavior::Idle, health: (100, 100)},
				Enemy{ pos: GridCoord {x:-10, y:-10}.center(), snapped_facing_vector: Direction::North, behavior: EnemyBehavior::Idle, health: (100, 100)},
				Enemy{ pos: GridCoord {x:12, y:12}.center(), snapped_facing_vector: Direction::North, behavior: EnemyBehavior::Idle, health: (100, 100)},
				Enemy{ pos: GridCoord {x:9, y:11}.center(), snapped_facing_vector: Direction::North, behavior: EnemyBehavior::Idle, health: (100, 100)}
			],
			ability_plots: vec![
				AbilityPlot{pos:GridCoord{x:-1, y:-2}, ability:MeleeAttack},
				AbilityPlot{pos:GridCoord{x:1,  y:-2}, ability:Armor},
				AbilityPlot{pos:GridCoord{x:2,  y:-1}, ability:RangeAttack},
				AbilityPlot{pos:GridCoord{x:2,  y:1}, ability:Vision},
				AbilityPlot{pos:GridCoord{x:1,  y:2}, ability:Build},
				AbilityPlot{pos:GridCoord{x:-1, y:2}, ability:Repair},
				AbilityPlot{pos:GridCoord{x:-2, y:-1}, ability:ButtonPress},
				AbilityPlot{pos:GridCoord{x:-2, y:1}, ability:Heal}
			],
		}
	}
	pub fn from_game_object(game_object: &GameObject) -> BattleContext{
		let device = game_object.player.map(|p| p.device).unwrap_or(DeviceId::Keyboard);
		BattleContext::new(device)
		//hydrate from save state if one exists
	}

	/// Setup lasts until the button is pressed for the first time
	pub fn in_setup(&self) -> bool{
		matches!(self.button.state, ButtonState::NeverPressed)
	}

	/// Hold Start to join, hold it again to leave. A device that disconnects during setup leaves.
	pub fn update_joins(&mut self, input_manager: &InputManager){
		let hold_ticks_needed = TICK_RATE; //1 second
		self.players.retain(|player| input_manager.is_connected(player.device));
		self.join_holds.retain(|device, _| input_manager.is_connected(*device));
		for (device, input) in input_manager.connected_devices(){
			if !input.btn_start{
				self.join_holds.remove(&device);
				continue;
			}
			let hold = self.join_holds.entry(device).or_insert(JoinHold{ticks: 0, done: false});
			if hold.done{
				continue;
			}
			hold.ticks += 1;
			if hold.ticks < hold_ticks_needed{
				continue;
			}
			hold.done = true;
			if let Some(index) = self.players.iter().position(|player| player.device == device){
				self.players.remove(index);
			}else if self.players.len() < MAX_PLAYERS{
				let slot = (0..MAX_PLAYERS)
					.find(|slot| self.players.iter().all(|player| player.slot != *slot))
					.unwrap_or(0);
				self.players.push(BattlePlayerContext::new(device, slot));
			}
		}
	}

	/// The button countdown ran out: clear the field, gather everyone at the button,
	/// remember the survival time and go back to setup. Players stay joined.
	pub fn reset_after_loss(&mut self){
		self.last_survival_ticks = Some(self.survival_ticks);
		self.survival_ticks = 0;
		self.enemies.clear();
		self.walls.clear();
		self.friendly_projectiles.clear();
		self.button.reset();
		//anyone holding Start right now must release it before it counts as a join/leave
		self.join_holds.clear();
		for player in &mut self.players{
			player.game_coord = BattlePlayerContext::spawn_point(player.slot);
			player.state = PlayerState::Standing;
			player.facing_vector = 0.0;
			player.snapped_facing_vector = Direction::East;
		}
	}

	/// Shared fog of war: every square any player can see
	pub fn get_visible_squares(&self) -> HashSet<GridCoord>{
		self.players.iter().flat_map(|player| self.visible_squares_for(player)).collect()
	}

	fn visible_squares_for(&self, player: &BattlePlayerContext) -> HashSet<GridCoord>{
		let player_square = player.game_coord.to_grid_coord();
		let center_square = GridCoord{x:0, y:0};
		let mut visible_squares = vec![center_square];
		for y in 1..=player.get_vision_range() as i32{
			visible_squares.push(center_square.to_north(y));
			for x in 1..=y{
				visible_squares.push(center_square.offset((-x, -y)));
				visible_squares.push(center_square.offset((x, -y)));
			}
		}

		//add all the other squares directly adjacent of diagonal to the center square
		visible_squares.push(center_square.to_west(1));
		visible_squares.push(center_square.to_east(1));
		visible_squares.push(center_square.to_south(1));
		visible_squares.push(center_square.offset((-1, 1)));
		visible_squares.push(center_square.offset((1, 1)));

		match player.snapped_facing_vector{
			Direction::North => (),
			Direction::South => {
				//flip all the y values
				visible_squares = visible_squares.iter().map(|coord| GridCoord{x: coord.x, y: -coord.y}).collect();
			},
			Direction::West => {
				//y becomes x, x becomes y
				visible_squares = visible_squares.iter().map(|coord| GridCoord{x: coord.y, y: coord.x}).collect();
			},
			Direction::East => {
				//y becomes -x, x becomes y
				visible_squares = visible_squares.iter().map(|coord| GridCoord{x: -coord.y, y: coord.x}).collect();
			}
		}
		//add player grid coordinates to all the visible squares
		visible_squares =  visible_squares
				.iter()
				.map(|coord| GridCoord{x: coord.x + player_square.x, y: coord.y + player_square.y})
				.collect();

		//get all walls that border the visible squares
		let all_corners = visible_squares
				.iter()
				.flat_map(|coord| vec![
					coord.top_left(),
					coord.top_right(),
					coord.bottom_left(),
					coord.bottom_right()
				])
				.collect::<HashSet<GameCoord>>();
		let relevant_walls = self.walls.iter().filter(|wall| wall.variant.blocks_sight()).filter(|wall| {
			let wall_corners = vec![wall.endpoints.0, wall.endpoints.1];
			wall_corners.iter().any(|corner| all_corners.contains(corner))
		});
		let start_point:(i32, i32) = match player.snapped_facing_vector{
			Direction::North => (player_square.center().x, player_square.center().y - GridCoord::grid_size()*0.4 as i32),
			Direction::South => (player_square.center().x, player_square.center().y + GridCoord::grid_size()*0.4 as i32),
			Direction::West => (player_square.center().x - GridCoord::grid_size()*0.4 as i32, player_square.center().y),
			Direction::East => (player_square.center().x + GridCoord::grid_size()*0.4 as i32, player_square.center().y),
		};
		let to_return: HashSet<GridCoord> =  visible_squares
			.into_iter()
			.filter(|square|{
				for wall in relevant_walls.clone() {
					let wall_endpoints = ((wall.endpoints.0.x, wall.endpoints.0.y),(wall.endpoints.1.x, wall.endpoints.1.y));
					let square_coords = (square.center().x, square.center().y);
					if line_to_line_intersect((start_point, square_coords), wall_endpoints){
						return false;
					}
				}
				return true;
			}).collect();
		to_return
	}

	pub fn get_learning_time(&self) -> u32{
		30
	}

	pub fn handle_tick(game_obj: &mut GameObject, input_manager: &InputManager, my_sound_manager: &mut SoundManager){
		let GameContext::Battle(battle_context) = &mut game_obj.phase else {unreachable!("Game object is not in Battle phase")};
		battle_context.round_time += 1;
		let learning_timer = battle_context.get_learning_time();

		//players can only join or leave during setup, before the button is first pressed
		if battle_context.in_setup(){
			battle_context.update_joins(input_manager);
			if battle_context.players.is_empty(){
				//everyone left: back to the title screen
				game_obj.player = None;
				game_obj.phase = GameContext::StartScreen(StartScreenContext::new());
				return;
			}
		}

		//check collisions for all players
		for battle_player in &mut battle_context.players{
			resolve_player_collisions(battle_player, &battle_context.walls);
		}

		//check collisions for all enemies
		for enemy in &mut battle_context.enemies{
			let enemy_grid_corner_coords = [
				enemy.pos.to_grid_coord().top_left(),
				enemy.pos.to_grid_coord().top_right(),
				enemy.pos.to_grid_coord().bottom_right(),
				enemy.pos.to_grid_coord().bottom_left()
			];
			let top_wall: Option<&WallSegment> = battle_context.walls.iter().filter(|wall| wall.variant.blocks_zombies()).find(|wall| {
				let wall_corners = (wall.endpoints.0, wall.endpoints.1);
				return (enemy_grid_corner_coords[0] == wall_corners.0 && enemy_grid_corner_coords[1] == wall_corners.1) || (enemy_grid_corner_coords[0] == wall_corners.1 && enemy_grid_corner_coords[1] == wall_corners.0);
			});
			let right_wall: Option<&WallSegment> = battle_context.walls.iter().filter(|wall| wall.variant.blocks_zombies()).find(|wall| {
				let wall_corners = (wall.endpoints.0, wall.endpoints.1);
				return (enemy_grid_corner_coords[1] == wall_corners.0 && enemy_grid_corner_coords[2] == wall_corners.1) || (enemy_grid_corner_coords[1] == wall_corners.1 && enemy_grid_corner_coords[2] == wall_corners.0);
			});
			let bottom_wall: Option<&WallSegment> = battle_context.walls.iter().filter(|wall| wall.variant.blocks_zombies()).find(|wall| {
				let wall_corners = (wall.endpoints.0, wall.endpoints.1);
				return (enemy_grid_corner_coords[2] == wall_corners.0 && enemy_grid_corner_coords[3] == wall_corners.1) || (enemy_grid_corner_coords[2] == wall_corners.1 && enemy_grid_corner_coords[3] == wall_corners.0);
			});
			let left_wall: Option<&WallSegment> = battle_context.walls.iter().filter(|wall| wall.variant.blocks_zombies()).find(|wall| {
				let wall_corners = (wall.endpoints.0, wall.endpoints.1);
				return (enemy_grid_corner_coords[3] == wall_corners.0 && enemy_grid_corner_coords[0] == wall_corners.1) || (enemy_grid_corner_coords[3] == wall_corners.1 && enemy_grid_corner_coords[0] == wall_corners.0);
			});
			let enemy_collisions = enemy.get_collisions(top_wall, right_wall, bottom_wall, left_wall);
			if enemy_collisions.0{
				//snap enemy to bottom of top wall
				enemy.pos.y = top_wall.unwrap().endpoints.0.y + GridCoord::grid_size()/2;
			}
			if enemy_collisions.1{
				//snap enemy to left of right wall
				enemy.pos.x = right_wall.unwrap().endpoints.0.x - GridCoord::grid_size()/2;
			}
			if enemy_collisions.2{
				//snap enemy to top of bottom wall
				enemy.pos.y = bottom_wall.unwrap().endpoints.0.y - GridCoord::grid_size()/2;
			}
			if enemy_collisions.3{
				//snap enemy to right of left wall
				enemy.pos.x = left_wall.unwrap().endpoints.0.x + GridCoord::grid_size()/2;
			}
		}

		match battle_context.state {
			BattleState::Starting => {
				battle_context.state = BattleState::Live;
				//load and start the music loop
				my_sound_manager.register_file("battle-bg", String::from("assets/sounds/Cool-Adventure-Intro.mp3"));
				my_sound_manager.play_registered_looping("bg", "battle-bg").set_volume(0.2);
			},
			BattleState::Live => {
				//TODO check for received moves
				//TODO update world
				battle_context.camera_state.follow_players(&battle_context.players);
				let in_setup = battle_context.in_setup();
				let button_pos = battle_context.button.pos;
				let mut button_pressed = false;
				for battle_player in &mut battle_context.players{
					let input_state = input_manager.get(battle_player.device);
					let event = update_player(battle_player, input_state, &battle_context.ability_plots, &mut battle_context.walls, learning_timer, button_pos, in_setup);
					button_pressed |= event == PlayerEvent::PressedButton;
				}
				let difficulty = tuning::difficulty(battle_context.survival_ticks);
				if button_pressed{
					battle_context.button.press(difficulty, &mut battle_context.rng);
				}
				if !battle_context.in_setup(){
					battle_context.survival_ticks += 1;
					if battle_context.button.update(difficulty) == ButtonEvent::Lost{
						battle_context.reset_after_loss();
						return;
					}
				}
				let player_squares: Vec<GridCoord> = battle_context.players.iter().map(|p| p.game_coord.to_grid_coord()).collect();
				//TODO handle enemy moves
				let all_enemies = battle_context.enemies.clone();
				for enemy in &mut battle_context.enemies{
					match &enemy.behavior{
						EnemyBehavior::Idle => {
							//if player is within 5 squares of enemy, switch to attacking
							//target the nearest player
							let enemy_square = enemy.pos.to_grid_coord();
							let Some(player_square) = player_squares.iter().copied().min_by(|a, b| {
								a.pythagorean_distance_to(&enemy_square).partial_cmp(&b.pythagorean_distance_to(&enemy_square)).unwrap()
							}) else { continue; };
							let player_distance = player_square.pythagorean_distance_to(&enemy_square);
							let walls = &battle_context.walls;
							let enemy_coords =  all_enemies.iter().map(|enemy| enemy.pos.to_grid_coord()).collect::<Vec<GridCoord>>();
							if player_distance <= 7.0{
								if let Some(path_to_player) = path_to(enemy_square, player_square, walls, &enemy_coords){
									enemy.behavior = EnemyBehavior::TargetPlayer(0, 150, path_to_player);
								}
							}else{
								if let Some(path_to_button) = path_to(enemy_square, battle_context.button.pos, walls, &enemy_coords) {
									enemy.behavior = EnemyBehavior::WalkToButton(0, 150, path_to_button);
								}else{
									//find closest wall to enemy
									let closest_wall = walls.iter().min_by(|wall1, wall2| {
										let wall1_distance = wall1.endpoints.0.pythagorean_distance_to(&enemy.pos) + wall1.endpoints.1.pythagorean_distance_to(&enemy.pos);
										let wall2_distance = wall2.endpoints.0.pythagorean_distance_to(&enemy.pos) + wall2.endpoints.1.pythagorean_distance_to(&enemy.pos);
										wall1_distance.partial_cmp(&wall2_distance).unwrap()
									});
									if let Some(wall) = closest_wall{
										//there should be 2 squares bordering the wall, find the one that's closest to the enemy
										//get the midpoint between the 2 game coords
										//get the slope between the 2 game coords
										//add and subtract half the grid width along the reciprocal of the slope to the midpoint
										//pick the one that's closest to the enemy
										let midpoint = GameCoord{x: (wall.endpoints.0.x + wall.endpoints.1.x)/2, y: (wall.endpoints.0.y + wall.endpoints.1.y)/2};
										let (dx, dy) = (wall.endpoints.1.x - wall.endpoints.0.x, wall.endpoints.1.y - wall.endpoints.0.y);
										let width = GridCoord::grid_size();
										let target_points = match (dx,dy){
											(0,_) => (GameCoord{x: midpoint.x - width/2 , y: midpoint.y}, GameCoord{x: midpoint.x + width/2, y: midpoint.y}),
											(_,0) => (GameCoord{x: midpoint.x, y: midpoint.y - width/2}, GameCoord{x: midpoint.x, y: midpoint.y + width/2}),
											(_,_) => {unreachable!("Diagonal walls should not exist")}
										};
										let target_grid_square = vec![target_points.0, target_points.1]
												.iter()
												.min_by(|point1, point2| {
													let distance1 = point1.pythagorean_distance_to(&enemy.pos);
													let distance2 = point2.pythagorean_distance_to(&enemy.pos);
													distance1.partial_cmp(&distance2).unwrap()
												}).unwrap_or(&target_points.0).to_grid_coord();
										//println!("Target grid square: {:?}", target_grid_square);

										let path_to_wall = path_to(enemy_square,target_grid_square, walls, &enemy_coords);
										if let Some(path) = path_to_wall {
											println!("We're attacking a wall");
											enemy.behavior = EnemyBehavior::AttackWalls(0, 150, path)
										}else{
											println!("No path to wall");
												enemy.behavior = EnemyBehavior::Idle;
										}
									} else{
										println!("No closest wall");
										enemy.behavior = EnemyBehavior::Idle;
									}
								}
							}
						},
						EnemyBehavior::WalkToButton(curr, max, _) if curr >= max => {
							println!("Walk to button time limit reached");
							enemy.behavior = EnemyBehavior::Idle;
						},
						EnemyBehavior::WalkToButton(curr, max, path)  if curr < max => {
							//println!("Walking to button square {} of {}", curr, max);
							if *curr == 0{
								println!("Started targeting button");
							}
							if let Some(next_square) = path.first(){
								if enemy.pos.to_grid_coord() == *next_square {
									enemy.behavior = EnemyBehavior::WalkToButton(curr + 1, *max, path[1..].to_vec());
								}else{
									//move towards the next square
									let target = next_square.center();
									let enemy_pos = enemy.pos;
									let angle = (target.y as f32 - enemy_pos.y as f32).atan2(target.x as f32 - enemy_pos.x as f32);

									enemy.pos.x += (angle.cos() * Enemy::speed()) as i32;
									enemy.pos.y += (angle.sin() * Enemy::speed()) as i32;
									enemy.behavior = EnemyBehavior::WalkToButton(curr + 1, *max, path.to_vec());
								}
							}else{
								enemy.behavior = EnemyBehavior::Idle;
							}
						},
						EnemyBehavior::TargetPlayer(curr, max, _) if curr >= max => {
							println!("Target player time limit reached");
							enemy.behavior = EnemyBehavior::Idle;
						},
						EnemyBehavior::TargetPlayer(curr, max, path) if curr < max => {
							//println!("Walking to target player {} of {}", curr, max);
							if *curr == 0{
								println!("Started targeting player");
							}
							if let Some(next_square) = path.first(){
								if enemy.pos.to_grid_coord() == *next_square {
									enemy.behavior = EnemyBehavior::WalkToButton(curr + 1, *max, path[1..].to_vec());
								}else{
									//move towards the next square
									let target = next_square.center();
									let enemy_pos = enemy.pos;
									let angle = (target.y as f32 - enemy_pos.y as f32).atan2(target.x as f32 - enemy_pos.x as f32);
									enemy.pos.x += (angle.cos() * Enemy::speed()) as i32;
									enemy.pos.y += (angle.sin() * Enemy::speed()) as i32;
									enemy.behavior = EnemyBehavior::WalkToButton(curr + 1, *max, path.to_vec());
								}
							}else{
								//println!("Path exhausted");
								enemy.behavior = EnemyBehavior::Idle;
							}
						},
						EnemyBehavior::AttackWalls(curr, max, _) if curr >= max => {
							println!("Attack walls time limit reached");
							enemy.behavior = EnemyBehavior::Idle;
						},
						EnemyBehavior::AttackWalls(curr, max, path) if curr < max => {
							//println!("Attacking walls {} of {}", curr, max);
							if *curr == 0{
								println!("Started targeting walls");
							}
							if let Some(next_square) = path.first(){
								if enemy.pos.to_grid_coord() == *next_square {
									enemy.behavior = EnemyBehavior::AttackWalls(curr + 1, *max, path[1..].to_vec());
								}else{
									//move towards the next square
									let target = next_square.center();
									let enemy_pos = enemy.pos;
									let angle = (target.y as f32 - enemy_pos.y as f32).atan2(target.x as f32 - enemy_pos.x as f32);

									enemy.pos.x += (angle.cos() * Enemy::speed()) as i32;
									enemy.pos.y += (angle.sin() * Enemy::speed()) as i32;
									enemy.behavior = EnemyBehavior::AttackWalls(curr + 1, *max, path.to_vec());
								}
							}else{
								//path exhausted
								//enemy.behavior = EnemyBehavior::Idle;
								//println!("Target walls path reached. {} of {}", curr, max);
								enemy.behavior = EnemyBehavior::WalkToButton(curr+1, *max, path.to_vec());
							}
						}
						EnemyBehavior::WalkToButton(_, _, _) => {
							todo!("Implement WalkToButton")
						}
						EnemyBehavior::TargetPlayer(_, _, _) => {
							todo!("Implement TargetPlayer")
						}
						EnemyBehavior::AttackWalls(_, _, _) => {
							todo!("Implement AttackWalls")
						}
					}
				}
				//TODO broadcast moves
			},
			BattleState::Finished => (),
		};
	}
}

#[derive(Clone, Copy, Debug)]
pub enum ActionButton {
	Primary,
	Secondary
}

pub fn draw_grid(canvas: &mut WindowCanvas, _background_texture: &Texture, ctx: &BattleContext){
	//starting from the camera position, get the grid square, get the top left corner, keep drawin vertical lines to the left and right until we've drawn 3/4 the width of the screen each direction
	//keep drawing horizontal lines to the top and botton until we've drawn 3/4 of the height of the screen
	let camera = &ctx.camera_state;
	let canvas_dimensions = canvas.output_size().unwrap();
	canvas.set_draw_color(Color::RGB(32,32,32));
	let start_point = camera.pos.to_grid_coord().top_left().to_display_coord(camera.pos, camera.scale, canvas_dimensions);
	let grid_width = GridCoord::grid_size();
	let mut x_offset = 0;
	while x_offset < (2 * canvas_dimensions.0 ){
		//draw a vertical line that's 120% of the height
		canvas.draw_line(Point::new(start_point.x + x_offset as i32, 0), Point::new(start_point.x + x_offset as i32, canvas_dimensions.1 as i32)).unwrap();
		canvas.draw_line(Point::new(start_point.x - x_offset as i32, 0), Point::new(start_point.x - x_offset as i32, canvas_dimensions.1 as i32)).unwrap();
		x_offset = x_offset + (grid_width as f32 * camera.scale) as u32;
	}
	let mut y_offset = 0;
	while y_offset < (2 * canvas_dimensions.1){
		canvas.draw_line(Point::new(0, start_point.y + y_offset as i32), Point::new(canvas_dimensions.0 as i32, start_point.y + y_offset as i32)).unwrap();
		canvas.draw_line(Point::new(0, start_point.y - y_offset as i32), Point::new(canvas_dimensions.0 as i32, start_point.y - y_offset as i32)).unwrap();
		y_offset = y_offset + (grid_width as f32 * camera.scale) as u32;
	}
}

pub trait BattleRenderable{
	fn render(&self, canvas: &mut WindowCanvas, background_texture: &Texture, ctx: &BattleContext);
}

pub fn render_battle(canvas: &mut WindowCanvas, background_texture: &Texture, ctx: &BattleContext){
	let canvas_size = canvas.output_size().unwrap();
	canvas.clear();
	canvas.set_draw_color(Color::RGB(0,0,16));
	canvas.fill_rect(Rect::new(0,0, canvas_size.0, canvas_size.1)).unwrap();
	//canvas.copy(background_texture, None, None).expect("Couldn't draw background texture.");
	draw_grid(canvas, background_texture, ctx);

	for wall in &ctx.walls{
		wall.render(canvas, background_texture, ctx);
	}
	for visible_grid_square in ctx.get_visible_squares(){
		canvas.set_draw_color(Color::RGB(32, 32, 32));
		canvas.fill_rect(
			Rect::from_center(
				visible_grid_square.center().to_display_coord(
					ctx.camera_state.pos,
					ctx.camera_state.scale,
					canvas_size
				),
				(GridCoord::grid_size() as f32 * 0.6) as u32,
				(GridCoord::grid_size() as f32 * 0.6) as u32
			)
		).unwrap();
	}
	ctx.button.render(canvas, background_texture, ctx);
	for ability_plot in &ctx.ability_plots{
		ability_plot.render(canvas, background_texture, ctx);
	}
	for player in &ctx.players{
		player.render(canvas, background_texture, ctx);
	}
	for enemy in &ctx.enemies{
		enemy.render(canvas, background_texture, ctx);
	}
	for player in &ctx.players{
		Hud::from_player(player).render(canvas, background_texture, ctx);
	}
	render_button_status(canvas, ctx, canvas_size);
	canvas.present();
}
/// Text along the bottom of the screen that every player can see: setup instructions and
/// the last survival time, or the round timer and the button countdown.
fn render_button_status(canvas: &mut WindowCanvas, ctx: &BattleContext, canvas_size: (u32, u32)){
	let ttf_context = sdl2::ttf::init().unwrap();
	//render_text stretches text to fit its box, so size boxes by character count
	let mut centred_line = |text: &str, color: Color, line_height: u32, from_bottom: i32|{
		let width = text.len() as u32 * line_height * 11 / 20;
		let rect = Rect::new((canvas_size.0 as i32 - width as i32) / 2, canvas_size.1 as i32 - from_bottom, width, line_height);
		render_text(canvas, &ttf_context, text, 48, color, rect);
	};
	match ctx.button.state{
		ButtonState::NeverPressed => {
			if let Some(ticks) = ctx.last_survival_ticks{
				centred_line(&format!("Survived {}", format_ticks(ticks)), Color::YELLOW, 56, 150);
			}
			centred_line("Hold Start to join or leave. Press the button to begin.", Color::WHITE, 32, 60);
		},
		ButtonState::Inactive{..} => {
			centred_line(&format!("Time {}", format_ticks(ctx.survival_ticks)), Color::WHITE, 40, 70);
		},
		ButtonState::Active{ticks_left} => {
			let seconds_left = (ticks_left + TICK_RATE - 1) / TICK_RATE;
			centred_line(&format!("PRESS THE BUTTON! {}", seconds_left), Color::RED, 48, 80);
		},
	}
}

/// Push a player back out of any wall they've moved into. Doors don't block players.
fn resolve_player_collisions(battle_player: &mut BattlePlayerContext, walls: &[WallSegment]){
	let player_grid_corner_coords = [
		battle_player.game_coord.to_grid_coord().top_left(),
		battle_player.game_coord.to_grid_coord().top_right(),
		battle_player.game_coord.to_grid_coord().bottom_right(),
		battle_player.game_coord.to_grid_coord().bottom_left()
	];
	//find wall above player if one exists
	let top_wall: Option<&WallSegment> = walls.iter().filter(|wall| wall.variant.blocks_players()).find(|wall| {
		let wall_corners = (wall.endpoints.0, wall.endpoints.1);
		return (player_grid_corner_coords[0] == wall_corners.0 && player_grid_corner_coords[1] == wall_corners.1) || (player_grid_corner_coords[0] == wall_corners.1 && player_grid_corner_coords[1] == wall_corners.0);
	});
	let right_wall: Option<&WallSegment> = walls.iter().filter(|wall| wall.variant.blocks_players()).find(|wall| {
		let wall_corners = (wall.endpoints.0, wall.endpoints.1);
		return (player_grid_corner_coords[1] == wall_corners.0 && player_grid_corner_coords[2] == wall_corners.1) || (player_grid_corner_coords[1] == wall_corners.1 && player_grid_corner_coords[2] == wall_corners.0);
	});
	let bottom_wall: Option<&WallSegment> = walls.iter().filter(|wall| wall.variant.blocks_players()).find(|wall| {
		let wall_corners = (wall.endpoints.0, wall.endpoints.1);
		return (player_grid_corner_coords[2] == wall_corners.0 && player_grid_corner_coords[3] == wall_corners.1) || (player_grid_corner_coords[2] == wall_corners.1 && player_grid_corner_coords[3] == wall_corners.0);
	});
	let left_wall: Option<&WallSegment> = walls.iter().filter(|wall| wall.variant.blocks_players()).find(|wall| {
		let wall_corners = (wall.endpoints.0, wall.endpoints.1);
		return (player_grid_corner_coords[3] == wall_corners.0 && player_grid_corner_coords[0] == wall_corners.1) || (player_grid_corner_coords[3] == wall_corners.1 && player_grid_corner_coords[0] == wall_corners.0);
	});
	let player_collisions = battle_player.get_collisions(top_wall, right_wall, bottom_wall, left_wall);
	if player_collisions.0{
		//snap player to bottom of top wall
		battle_player.game_coord.y = top_wall.unwrap().endpoints.0.y + GridCoord::grid_size()/2;
	}
	if player_collisions.1{
		//snap player to left of right wall
		battle_player.game_coord.x = right_wall.unwrap().endpoints.0.x - GridCoord::grid_size()/2;
	}
	if player_collisions.2{
		//snap player to top of bottom wall
		battle_player.game_coord.y = bottom_wall.unwrap().endpoints.0.y - GridCoord::grid_size()/2;
	}
	if player_collisions.3{
		//snap player to right of left wall
		battle_player.game_coord.x = left_wall.unwrap().endpoints.0.x + GridCoord::grid_size()/2;
	}
}

/// Advance one player's state machine (moving, learning, building, ...) from their device's input
fn update_player(battle_player: &mut BattlePlayerContext, input_state: &InputState, ability_plots: &[AbilityPlot], walls: &mut Vec<WallSegment>, learning_timer: u32, button_pos: GridCoord, in_setup: bool) -> PlayerEvent{
	match (&battle_player.state, get_player_intent_vector(input_state), &input_state.btn_down, &input_state.btn_right){
		(PlayerState::Standing, None, false, false) => (),
		(PlayerState::Standing, Some(x), false, false) => {
			battle_player.facing_vector = x;
			battle_player.snapped_facing_vector = Direction::from_facing_vector(x);
			const RUNNING_SPEED: f32 = BattlePlayerContext::running_speed();
			battle_player.game_coord.y -= (battle_player.facing_vector.sin() * RUNNING_SPEED) as i32;
			battle_player.game_coord.x += (battle_player.facing_vector.cos() * RUNNING_SPEED) as i32;
			battle_player.state = PlayerState::Running;
		},
		(PlayerState::Standing,_, true, false) =>{
			//if players are standing in a learning zone, switch to learning state
			let player_grid = battle_player.game_coord.to_grid_coord();
			let player_in_plot = ability_plots.iter().find(|plot| plot.pos == player_grid);
			if let Some(_) = player_in_plot {
				battle_player.state = PlayerState::Learning(ActionButton::Primary, 0, learning_timer)
			}else {
				//otherwise, activate the ability assigned to primary
				battle_player.state = activation_state(battle_player.ability_primary, battle_player, button_pos, in_setup);
			}
		},
		(PlayerState::Standing,_, false, true) =>{
			//if players are standing in a learning zone, switch to learning state
			let player_grid = battle_player.game_coord.to_grid_coord();
			let player_in_plot = ability_plots.iter().find(|plot| plot.pos == player_grid);
			if let Some(_) = player_in_plot {
				battle_player.state = PlayerState::Learning(ActionButton::Secondary, 0, learning_timer)
			}else{
				//otherwise, activate the ability assigned to secondary
				battle_player.state = activation_state(battle_player.ability_secondary, battle_player, button_pos, in_setup);
			}
		},
		(PlayerState::Standing, _, true, true) => {
			//both action buttons held: ignore until we decide what that should do
		},
		(PlayerState::Running, Some(x), false, false) => {
			//still running
			battle_player.facing_vector = x;
			battle_player.snapped_facing_vector = Direction::from_facing_vector(x);
			const RUNNING_SPEED: f32 = BattlePlayerContext::running_speed();
			battle_player.game_coord.x += (battle_player.facing_vector.cos() * RUNNING_SPEED) as i32;
			battle_player.game_coord.y -= (battle_player.facing_vector.sin() * RUNNING_SPEED) as i32;
		},
		(PlayerState::Running, _, true, false) =>{
			battle_player.state = PlayerState::Learning(ActionButton::Primary, 0, learning_timer)
		},
		(PlayerState::Running, _, false, true) =>{
			battle_player.state = PlayerState::Learning(ActionButton::Secondary, 0, learning_timer)
		},
		(PlayerState::Running, None, _, _) =>{
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::Running, _, true, true) =>{
			//both action buttons held: stop
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::Learning(_,_,_),_,false,false) =>{
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::Learning(ActionButton::Primary, curr, max), _, true, false) if curr < max => {
			//if player is standing in a learning zone
			let player_grid = battle_player.game_coord.to_grid_coord();
			let player_in_plot = ability_plots.iter().find(|plot| plot.pos == player_grid);
			if let Some(_) = player_in_plot {
				battle_player.state = PlayerState::Learning(ActionButton::Primary, curr+1, *max);
			}else{
				battle_player.state = PlayerState::Standing;
			}
		},
		(PlayerState::Learning(ActionButton::Primary, curr, max), _, true, false) if curr >= max => {
			let player_grid_square = battle_player.game_coord.to_grid_coord();
			let active_plot = ability_plots.iter()
					.find(|plot| plot.pos == player_grid_square);
			if let Some(plot) = active_plot {
				battle_player.ability_primary = plot.ability;
			}
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::Learning(ActionButton::Secondary, curr, max), _, false, true) if curr < max => {
			let player_grid = battle_player.game_coord.to_grid_coord();
			let player_in_plot = ability_plots.iter().find(|plot| plot.pos == player_grid);
			if let Some(_) = player_in_plot {
				battle_player.state = PlayerState::Learning(ActionButton::Secondary, curr+1, *max);
			}else{
				battle_player.state = PlayerState::Standing;
			}
		}
		(PlayerState::Learning(ActionButton::Secondary, curr, max), _, false, true) if curr >= max => {
			let player_grid_square = battle_player.game_coord.to_grid_coord();
			let active_plot = ability_plots.iter()
					.find(|plot| plot.pos == player_grid_square);
			if let Some(plot) = active_plot {
				battle_player.ability_secondary = plot.ability;
			}
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::Learning(_,_,_), _, _, _) => {
			//switched buttons or pressed both mid-learn: cancel
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::BuildPlacing(_,_), None, false, false) => {
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::BuildPlacing(_,_), Some(angle), false, false) => {
			battle_player.state = PlayerState::Running;
			battle_player.facing_vector = angle;
			battle_player.snapped_facing_vector = Direction::from_facing_vector(angle);
		},
		(PlayerState::BuildPlacing(curr, max), facing, true, false) if curr < max => {
			if let Some(x) = facing {
				battle_player.snapped_facing_vector = Direction::from_facing_vector(x);
				battle_player.facing_vector = x;
			}
			battle_player.state = match battle_player.ability_primary {
				Build => PlayerState::BuildPlacing(curr+1, *max),
				_ => PlayerState::Standing
			};
		},
		(PlayerState::BuildPlacing(curr, max), _, true, false) if curr >= max => {
			if let Build = battle_player.ability_primary {
				let build_endpoints = match battle_player.snapped_facing_vector{
					Direction::North => (battle_player.game_coord.to_grid_coord().top_left(), battle_player.game_coord.to_grid_coord().top_right()),
					Direction::South => (battle_player.game_coord.to_grid_coord().bottom_left(), battle_player.game_coord.to_grid_coord().bottom_right()),
					Direction::West => (battle_player.game_coord.to_grid_coord().top_left(), battle_player.game_coord.to_grid_coord().bottom_left()),
					Direction::East => (battle_player.game_coord.to_grid_coord().top_right(), battle_player.game_coord.to_grid_coord().bottom_right())
				};
				let new_wall = WallSegment::new(build_endpoints);
				if walls.iter().all(|wall| wall.endpoints != new_wall.endpoints){
					walls.push(new_wall);
				}
			}
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::BuildPlacing(curr, max), facing, false, true) if curr < max => {
			if let Some(x) = facing {
				battle_player.snapped_facing_vector = Direction::from_facing_vector(x);
				battle_player.facing_vector = x;
			}
			battle_player.state = match battle_player.ability_secondary {
				Build => PlayerState::BuildPlacing(curr+1, *max),
				_ => PlayerState::Standing
			};
		},
		(PlayerState::BuildPlacing(curr, max), _, false, true) if curr >= max => {
			if let Build = battle_player.ability_secondary {
				let build_endpoints = match battle_player.snapped_facing_vector{
					Direction::North => (battle_player.game_coord.to_grid_coord().top_left(), battle_player.game_coord.to_grid_coord().top_right()),
					Direction::South => (battle_player.game_coord.to_grid_coord().bottom_left(), battle_player.game_coord.to_grid_coord().bottom_right()),
					Direction::West => (battle_player.game_coord.to_grid_coord().top_left(), battle_player.game_coord.to_grid_coord().bottom_left()),
					Direction::East => (battle_player.game_coord.to_grid_coord().top_right(), battle_player.game_coord.to_grid_coord().bottom_right())
				};
				let new_wall = WallSegment::new(build_endpoints);
				if walls.iter().all(|wall| wall.endpoints != new_wall.endpoints){
					walls.push(new_wall);
				}
			}
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::BuildPlacing(_, _), _, _, _) => {
			//switched buttons or pressed both mid-build: cancel
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::MeleeAttacking(_,_), _, _, _) => {
			battle_player.state = PlayerState::Standing;
			//TODO implement
		},
		(PlayerState::RangeTargeting, _, _, _) =>{
			battle_player.state = PlayerState::Standing;
			//TODO implement
		},
		(PlayerState::Healing(_,_), _, _, _) =>{
			battle_player.state = PlayerState::Standing;
			//TODO implement
		},
		(PlayerState::Repairing(_,_), _, _, _) =>{
			battle_player.state = PlayerState::Standing;
			//TODO implement
		},
		(PlayerState::ButtonPressing(_, _), Some(_), _, _) =>{
			//moving cancels the press with no partial progress
			battle_player.state = PlayerState::Standing;
		},
		(PlayerState::ButtonPressing(curr, max), None, primary, secondary) =>{
			//keep holding the same action button that has Press in its slot
			let still_holding = (*primary && !*secondary && matches!(battle_player.ability_primary, ButtonPress))
				|| (*secondary && !*primary && matches!(battle_player.ability_secondary, ButtonPress));
			if !still_holding{
				battle_player.state = PlayerState::Standing;
			}else if curr + 1 >= *max{
				battle_player.state = PlayerState::Standing;
				return PlayerEvent::PressedButton;
			}else{
				battle_player.state = PlayerState::ButtonPressing(curr + 1, *max);
			}
		},
		(PlayerState::RangeAttacking(_,_), _, _, _) | (PlayerState::BuildChoosing, _, _, _) =>{
			battle_player.state = PlayerState::Standing;
			//TODO implement
		},
	}
	PlayerEvent::None
}

/// Something a player did that affects the rest of the battle
#[derive(Clone, Copy, Debug, PartialEq)]
enum PlayerEvent{
	None,
	PressedButton,
}

/// The state a player enters when using an ability (not learning one).
/// During setup only Press works, and Press only works next to the button.
fn activation_state(ability: Ability, battle_player: &BattlePlayerContext, button_pos: GridCoord, in_setup: bool) -> PlayerState{
	if in_setup && !matches!(ability, ButtonPress){
		return PlayerState::Standing;
	}
	match ability {
		Blank => PlayerState::Standing,
		MeleeAttack => PlayerState::MeleeAttacking(0, 25),
		Armor => PlayerState::Standing,
		RangeAttack => PlayerState::RangeTargeting,
		Vision => PlayerState::Standing,
		Build => PlayerState::BuildPlacing(0, 25),
		Repair => PlayerState::Repairing(0, 25),
		ButtonPress if is_next_to_button(battle_player, button_pos) => PlayerState::ButtonPressing(0, tuning::seconds(tuning::PRESS_SECONDS)),
		ButtonPress => PlayerState::Standing,
		Heal => PlayerState::Healing(0, 25)
	}
}

/// On the button's tile or one of the 8 around it
fn is_next_to_button(battle_player: &BattlePlayerContext, button_pos: GridCoord) -> bool{
	let tile = battle_player.game_coord.to_grid_coord();
	(tile.x - button_pos.x).abs() <= 1 && (tile.y - button_pos.y).abs() <= 1
}

#[cfg(test)]
mod join_tests {
	use super::*;
	use crate::game_context::Player;

	const PAD_A: DeviceId = DeviceId::Gamepad(7);
	const PAD_B: DeviceId = DeviceId::Gamepad(8);

	fn hold_start(battle: &mut BattleContext, input: &mut InputManager, device: DeviceId, ticks: u32){
		input.input_for_test(device).btn_start = true;
		for _ in 0..ticks{
			battle.update_joins(input);
		}
	}

	fn release_start(battle: &mut BattleContext, input: &mut InputManager, device: DeviceId){
		input.input_for_test(device).btn_start = false;
		battle.update_joins(input);
	}

	fn devices(battle: &BattleContext) -> Vec<DeviceId>{
		battle.players.iter().map(|p| p.device).collect()
	}

	#[test]
	fn title_device_still_holding_start_does_not_leave(){
		let mut input = InputManager::new();
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		hold_start(&mut battle, &mut input, DeviceId::Keyboard, TICK_RATE * 3);
		assert_eq!(devices(&battle), vec![DeviceId::Keyboard]);
	}

	#[test]
	fn holding_start_for_a_second_joins_and_a_tap_does_not(){
		let mut input = InputManager::new();
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		hold_start(&mut battle, &mut input, PAD_A, TICK_RATE - 1);
		release_start(&mut battle, &mut input, PAD_A);
		assert_eq!(battle.players.len(), 1, "a short hold must not join");
		hold_start(&mut battle, &mut input, PAD_A, TICK_RATE);
		assert_eq!(devices(&battle), vec![DeviceId::Keyboard, PAD_A]);
		assert_eq!(battle.players[1].slot, 1);
	}

	#[test]
	fn joining_requires_release_before_leaving(){
		let mut input = InputManager::new();
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		hold_start(&mut battle, &mut input, PAD_A, TICK_RATE);
		assert_eq!(battle.players.len(), 2);
		for _ in 0..TICK_RATE * 2{
			hold_start(&mut battle, &mut input, PAD_A, 1);
			assert_eq!(battle.players.len(), 2, "one long hold joins once and does not then leave");
		}
		release_start(&mut battle, &mut input, PAD_A);
		hold_start(&mut battle, &mut input, PAD_A, TICK_RATE);
		assert_eq!(devices(&battle), vec![DeviceId::Keyboard]);
	}

	#[test]
	fn freed_slot_is_reused_and_player_count_is_capped(){
		let mut input = InputManager::new();
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		for id in 1..=5{
			hold_start(&mut battle, &mut input, DeviceId::Gamepad(id), TICK_RATE);
		}
		assert_eq!(battle.players.len(), MAX_PLAYERS);
		//slot 1's player leaves, then the waiting fifth pad joins into slot 1
		release_start(&mut battle, &mut input, DeviceId::Gamepad(1));
		hold_start(&mut battle, &mut input, DeviceId::Gamepad(1), TICK_RATE);
		release_start(&mut battle, &mut input, DeviceId::Gamepad(5));
		hold_start(&mut battle, &mut input, DeviceId::Gamepad(5), TICK_RATE);
		let joined = battle.players.iter().find(|p| p.device == DeviceId::Gamepad(5)).unwrap();
		assert_eq!(joined.slot, 1);
	}

	#[test]
	fn disconnect_during_setup_removes_the_player(){
		let mut input = InputManager::new();
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		hold_start(&mut battle, &mut input, PAD_B, TICK_RATE);
		assert_eq!(battle.players.len(), 2);
		input.disconnect_for_test(PAD_B);
		battle.update_joins(&input);
		assert_eq!(devices(&battle), vec![DeviceId::Keyboard]);
	}

	#[test]
	fn everyone_leaving_returns_to_the_title_screen(){
		let mut input = InputManager::new();
		let mut sound = SoundManager::new();
		let mut game = GameObject{
			phase: GameContext::Battle(BattleContext::new(PAD_A)),
			player: Some(Player{device: PAD_A}),
		};
		//skip the Starting state, which starts the music
		if let GameContext::Battle(battle) = &mut game.phase{
			battle.state = BattleState::Live;
		}
		input.input_for_test(PAD_A).btn_start = false;
		BattleContext::handle_tick(&mut game, &input, &mut sound);
		input.input_for_test(PAD_A).btn_start = true;
		for _ in 0..TICK_RATE{
			BattleContext::handle_tick(&mut game, &input, &mut sound);
		}
		assert!(matches!(game.phase, GameContext::StartScreen(_)));
		assert!(game.player.is_none());
	}

	#[test]
	fn camera_zooms_out_to_fit_spread_out_players(){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		let mut far = BattlePlayerContext::new(PAD_A, 1);
		far.game_coord = GameCoord{x: 2000, y: 0};
		battle.players.push(far);
		for _ in 0..200{
			battle.camera_state.follow_players(&battle.players);
		}
		assert!(battle.camera_state.scale < 0.6, "scale was {}", battle.camera_state.scale);
		assert!(battle.camera_state.pos.x > 800 && battle.camera_state.pos.x < 1200, "camera x was {}", battle.camera_state.pos.x);
	}
}

#[cfg(test)]
mod round_tests {
	use super::*;
	use crate::game_context::Player;

	const PAD: DeviceId = DeviceId::Gamepad(3);

	/// A battle already past its first tick (so no music), with the keyboard player holding Press in primary
	fn new_game() -> (GameObject, InputManager, SoundManager){
		let mut battle = BattleContext::new(DeviceId::Keyboard);
		battle.state = BattleState::Live;
		battle.rng = Rng::new(99);
		battle.players[0].ability_primary = ButtonPress;
		let game = GameObject{ phase: GameContext::Battle(battle), player: Some(Player{device: DeviceId::Keyboard}) };
		(game, InputManager::new(), SoundManager::new())
	}

	fn battle(game: &mut GameObject) -> &mut BattleContext{
		let GameContext::Battle(battle) = &mut game.phase else { panic!("not in battle") };
		battle
	}

	fn tick(game: &mut GameObject, input: &InputManager, sound: &mut SoundManager, times: u32){
		for _ in 0..times{
			BattleContext::handle_tick(game, input, sound);
		}
	}

	fn press_ticks() -> u32{
		tuning::seconds(tuning::PRESS_SECONDS)
	}

	#[test]
	fn holding_press_next_to_the_button_starts_the_round_and_closes_joining(){
		let (mut game, mut input, mut sound) = new_game();
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, press_ticks() - 1);
		assert!(battle(&mut game).in_setup(), "the press bar hasn't filled yet");
		tick(&mut game, &input, &mut sound, 2);
		assert!(!battle(&mut game).in_setup(), "a full press starts the round");
		assert!(matches!(battle(&mut game).button.state, ButtonState::Inactive{..}));

		input.input_for_test(PAD).btn_start = true;
		tick(&mut game, &input, &mut sound, TICK_RATE * 2);
		assert_eq!(battle(&mut game).players.len(), 1, "no joining once the round has started");
	}

	#[test]
	fn press_needs_to_be_next_to_the_button(){
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).players[0].game_coord = GridCoord{x: 3, y: 3}.center();
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, press_ticks() * 2);
		assert!(battle(&mut game).in_setup());
	}

	#[test]
	fn moving_or_releasing_cancels_the_press(){
		let (mut game, mut input, mut sound) = new_game();
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, press_ticks() - 3);
		input.input_for_test(DeviceId::Keyboard).dpad_left = true;
		tick(&mut game, &input, &mut sound, 1);
		input.input_for_test(DeviceId::Keyboard).dpad_left = false;
		assert!(matches!(battle(&mut game).players[0].state, PlayerState::Standing));
		//starting again needs a full bar, not just the last few ticks
		tick(&mut game, &input, &mut sound, 5);
		assert!(battle(&mut game).in_setup());

		input.input_for_test(DeviceId::Keyboard).btn_down = false;
		tick(&mut game, &input, &mut sound, 1);
		assert!(matches!(battle(&mut game).players[0].state, PlayerState::Standing));
	}

	#[test]
	fn other_abilities_do_nothing_during_setup(){
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).players[0].ability_primary = Build;
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, 60);
		assert!(battle(&mut game).walls.is_empty());
		assert!(matches!(battle(&mut game).players[0].state, PlayerState::Standing));
	}

	#[test]
	fn losing_clears_the_field_and_returns_to_setup(){
		let (mut game, mut input, mut sound) = new_game();
		input.input_for_test(PAD).btn_start = true;
		tick(&mut game, &input, &mut sound, TICK_RATE);
		input.input_for_test(PAD).btn_start = false;
		assert_eq!(battle(&mut game).players.len(), 2);

		{
			let battle = battle(&mut game);
			battle.button.state = ButtonState::Active{ticks_left: 0};
			battle.survival_ticks = 500;
			battle.walls.push(WallSegment::new((GridCoord{x: 4, y: 4}.top_left(), GridCoord{x: 4, y: 4}.top_right())));
			battle.players[1].game_coord = GridCoord{x: 9, y: -6}.center();
			battle.players[1].ability_primary = Build;
		}
		tick(&mut game, &input, &mut sound, 1);

		let battle = battle(&mut game);
		assert!(battle.in_setup());
		assert_eq!(battle.last_survival_ticks, Some(501));
		assert_eq!(battle.survival_ticks, 0);
		assert!(battle.walls.is_empty());
		assert!(battle.enemies.is_empty());
		assert_eq!(battle.players.len(), 2, "players stay joined");
		assert_eq!(battle.players[1].game_coord, BattlePlayerContext::spawn_point(1));
		assert!(matches!(battle.players[1].ability_primary, Build), "abilities are kept");
	}

	#[test]
	fn active_button_pressed_in_time_survives(){
		let (mut game, mut input, mut sound) = new_game();
		battle(&mut game).button.state = ButtonState::Active{ticks_left: press_ticks() + 5};
		input.input_for_test(DeviceId::Keyboard).btn_down = true;
		tick(&mut game, &input, &mut sound, press_ticks() + 1);
		assert!(matches!(battle(&mut game).button.state, ButtonState::Inactive{..}));
		assert!(battle(&mut game).last_survival_ticks.is_none());
	}
}
