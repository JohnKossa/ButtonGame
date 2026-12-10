use std::collections::HashMap;
use sdl2::image::LoadTexture;
use sdl2::render::{Texture, TextureCreator};
use sdl2::video::WindowContext;
use crate::battle_objects::battle_player::Ability;

/// The ability icon textures, loaded once at startup
pub struct AbilityIcons<'a>{
	textures: HashMap<&'static str, Texture<'a>>,
}

impl<'a> AbilityIcons<'a>{
	pub fn load(texture_creator: &'a TextureCreator<WindowContext>) -> AbilityIcons<'a>{
		let mut textures = HashMap::new();
		for ability in Ability::ALL{
			let (name, path) = (ability.icon_name().unwrap(), ability.icon_path().unwrap());
			let texture = texture_creator.load_texture(&path)
				.unwrap_or_else(|e| panic!("Couldn't load ability icon {}: {}", path, e));
			textures.insert(name, texture);
		}
		AbilityIcons{ textures }
	}

	/// The icon for this ability, if it has one (Blank doesn't)
	pub fn get(&self, ability: Ability) -> Option<&Texture<'a>>{
		ability.icon_name().and_then(|name| self.textures.get(name))
	}
}

#[cfg(test)]
mod tests{
	use super::*;

	#[test]
	fn every_ability_has_an_icon_file_and_blank_has_none(){
		for ability in Ability::ALL{
			let path = ability.icon_path().unwrap();
			assert!(std::path::Path::new(&path).is_file(), "missing icon {}", path);
		}
		assert!(Ability::Blank.icon_path().is_none());
	}
}
