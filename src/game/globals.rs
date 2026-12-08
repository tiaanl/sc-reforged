use std::{
    cell::{RefCell, RefMut},
    path::Path,
    sync::OnceLock,
};

use send_wrapper::SendWrapper;

use crate::{
    engine::renderer::Gpu,
    game::{
        assets::{images::Images, models::Models, motions::Motions, sprites::Sprites},
        file_system::FileSystem,
        render::textures::Textures,
        ui::{
            interface_textures::InterfaceTextures, window_bases::WindowBases,
            windows::window_manager::WindowManager,
        },
    },
};

static GPU: OnceLock<Gpu> = OnceLock::new();
static FILE_SYSTEM: OnceLock<FileSystem> = OnceLock::new();
static WINDOW_BASES: OnceLock<WindowBases> = OnceLock::new();
static IMAGES: OnceLock<Images> = OnceLock::new();
static MODELS: OnceLock<Models> = OnceLock::new();
static MOTIONS: OnceLock<Motions> = OnceLock::new();
static TEXTURES: OnceLock<Textures> = OnceLock::new();
static SPRITES: OnceLock<Sprites> = OnceLock::new();
static INTERFACE_TEXTURES: OnceLock<InterfaceTextures> = OnceLock::new();
static WINDOW_MANAGER: OnceLock<SendWrapper<RefCell<WindowManager>>> = OnceLock::new();

pub fn init(root_dir: impl AsRef<Path>, gpu: Gpu) -> Result<(), Box<dyn std::error::Error>> {
    let _ = GPU.set(gpu);
    let _ = FILE_SYSTEM.set(FileSystem::new(root_dir)?);
    let _ = WINDOW_BASES.set(WindowBases::new()?);
    let _ = IMAGES.set(Images::default());
    let _ = MODELS.set(Models::default());
    let _ = MOTIONS.set(Motions::default());
    let _ = TEXTURES.set(Textures::default());
    let _ = SPRITES.set(Sprites::default());
    let _ = INTERFACE_TEXTURES.set(InterfaceTextures::new(images(), textures(), sprites())?);
    let _ = WINDOW_MANAGER.set(SendWrapper::new(RefCell::new(WindowManager::default())));

    Ok(())
}

pub fn gpu() -> &'static Gpu {
    GPU.get().unwrap()
}

pub fn file_system() -> &'static FileSystem {
    FILE_SYSTEM.get().unwrap()
}

pub fn window_bases() -> &'static WindowBases {
    WINDOW_BASES.get().unwrap()
}

pub fn images() -> &'static Images {
    IMAGES.get().unwrap()
}

pub fn models() -> &'static Models {
    MODELS.get().unwrap()
}

pub fn motions() -> &'static Motions {
    MOTIONS.get().unwrap()
}

pub fn textures() -> &'static Textures {
    TEXTURES.get().unwrap()
}

pub fn sprites() -> &'static Sprites {
    SPRITES.get().unwrap()
}

pub fn interface_textures() -> &'static InterfaceTextures {
    INTERFACE_TEXTURES.get().unwrap()
}

pub fn window_manager() -> RefMut<'static, WindowManager> {
    WINDOW_MANAGER.get().unwrap().borrow_mut()
}
