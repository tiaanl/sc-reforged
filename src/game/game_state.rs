use std::path::PathBuf;

use glam::UVec2;

use crate::{
    engine::{
        assets::AssetError,
        input::InputEvent,
        renderer::{RenderContext, RenderTarget, SurfaceDesc},
    },
    game::{
        assets::config::campaign_def::CampaignDefs,
        config::load_config,
        data::{
            Data,
            campaign::{Campaign, Difficulty},
        },
        ui::{
            render::window_renderer::WindowRenderer,
            windows::{
                actions::WindowManagerAction,
                bottombar::new_bottombar_window,
                difficulty_selection::new_difficulty_selection_window,
                main_menu::new_main_menu_window,
                mission_equip::new_mission_equip_window,
                mission_hr::new_mission_hr_window,
                mission_planning::new_mission_planning_window,
                window::Window,
                window_manager::{WindowLayoutContext, WindowManager},
            },
        },
        world_layer::WorldLayer,
    },
};

/// The main state of the game.
pub struct GameState {
    /// Main data for the game.
    data: Data,

    window_manager: WindowManager,
    window_renderer: WindowRenderer,

    campaign_defs: CampaignDefs,

    surface_size: UVec2,
    surface_format: wgpu::TextureFormat,
    world_layer: Option<WorldLayer>,
}

impl GameState {
    pub fn new(surface_desc: &SurfaceDesc) -> Result<Self, AssetError> {
        let campaign_defs = load_config(PathBuf::from("config").join("campaign_defs.txt"))?;

        let data = Data::default();

        let mut window_manager = WindowManager::default();
        let window_renderer = WindowRenderer::new(surface_desc);

        let context = WindowLayoutContext {
            screen_dx: surface_desc.size.x as i32,
            screen_dy: surface_desc.size.y as i32,
        };

        let main_menu_window = new_main_menu_window(&context)?;
        window_manager.push(main_menu_window);

        Ok(Self {
            data,

            window_manager,
            window_renderer,

            campaign_defs,

            surface_size: surface_desc.size,
            surface_format: surface_desc.format,
            world_layer: None,
        })
    }

    /// Updates the world and UI for the new framebuffer size.
    pub fn resize(&mut self, size: UVec2) {
        self.surface_size = size;
        if let Some(world_layer) = &mut self.world_layer {
            world_layer.resize(size);
        }
        self.window_manager.resize(size, &mut self.window_renderer);
    }

    /// Dispatches input to the UI and forwards unconsumed events to the world.
    pub fn input(&mut self, event: &InputEvent) {
        let ui_consumed = self.window_manager.input(event);

        self.process_ui_actions();

        if !ui_consumed && let Some(world_layer) = &mut self.world_layer {
            world_layer.input(event);
        }
    }

    /// Advances the world and UI, then applies actions emitted during the update.
    pub fn update(&mut self, delta_time: f32) {
        if let Some(world_layer) = &mut self.world_layer {
            world_layer.update(delta_time);
        }
        self.window_manager.update(delta_time, &self.data);
        self.process_ui_actions();
    }

    /// Applies one batch in emission order, even if an earlier action fails.
    fn process_ui_actions(&mut self) {
        for action in self.window_manager.take_actions() {
            if let Err(err) = self.handle_ui_action(action) {
                tracing::error!("Failed to process UI action: {err}");
            }
        }
    }

    /// Applies a UI request directly so the game never queues its own follow-up actions.
    fn handle_ui_action(&mut self, action: WindowManagerAction) -> Result<(), AssetError> {
        use WindowManagerAction::*;

        match action {
            DataAction(action) => self.data.action(action),
            Quit => tracing::info!("Quit game!"),
            StartWithDifficulty(difficulty) => self.start_with_difficulty(difficulty)?,
            StartCampaign(name) => self.start_campaign(&name)?,
            ShowDifficultySelectionWindow => self.show_difficulty_selection()?,
            ShowMissionPlanning => self.show_mission_planning()?,
            ShowMissionHr => self.show_mission_hr()?,
            ShowMissionEquip => self.show_mission_equip()?,
        }
        Ok(())
    }

    /// Opens planning once the campaign has its chosen difficulty.
    fn start_with_difficulty(&mut self, difficulty: Difficulty) -> Result<(), AssetError> {
        self.next_campaign()?;
        if let Some(campaign) = &mut self.data.campaign {
            campaign.difficulty = difficulty;
            self.show_mission_planning()?;
        }
        Ok(())
    }

    /// Opens the difficulty dialog above the current screen.
    fn show_difficulty_selection(&mut self) -> Result<(), AssetError> {
        self.window_manager.push(new_difficulty_selection_window()?);
        Ok(())
    }

    /// Replaces the current stack only after the new screen has loaded.
    fn replace_screen(&mut self, window: Window) {
        self.window_manager.clear();
        self.window_manager.push(window);
    }

    /// Shows the active campaign's objectives and start time.
    fn show_mission_planning(&mut self) -> Result<(), AssetError> {
        let context = WindowLayoutContext::new(WindowManager::UI_SIZE);
        self.replace_screen(new_mission_planning_window(&self.data, &context)?);
        Ok(())
    }

    /// Opens the team management screen.
    fn show_mission_hr(&mut self) -> Result<(), AssetError> {
        let context = WindowLayoutContext::new(WindowManager::UI_SIZE);
        self.replace_screen(new_mission_hr_window(&self.data, &context)?);
        Ok(())
    }

    /// Opens the equipment screen.
    fn show_mission_equip(&mut self) -> Result<(), AssetError> {
        let context = WindowLayoutContext::new(WindowManager::UI_SIZE);
        self.replace_screen(new_mission_equip_window(&context)?);
        Ok(())
    }

    pub fn render(&mut self, render_context: &mut RenderContext, render_target: &RenderTarget) {
        if let Some(world_layer) = &mut self.world_layer {
            world_layer.render(render_context, render_target);
        } else {
            clear_render_target(render_context, render_target);
        }

        self.window_manager
            .render(render_context, render_target, &mut self.window_renderer);
    }

    fn next_campaign(&mut self) -> Result<(), AssetError> {
        let start = self.data.campaign_index.map(|index| index + 1).unwrap_or(0);

        self.data.campaign_index = self
            .campaign_defs
            .campaign_defs
            .iter()
            .skip(start)
            .position(|campaign_def| !campaign_def.exclude_from_campaign_tree);

        let Some(campaign_def) = self
            .data
            .campaign_index
            .and_then(|index| self.campaign_defs.campaign_defs.get(index))
        else {
            return Ok(());
        };

        self.data.campaign = Some(Campaign::new(campaign_def)?);

        Ok(())
    }

    fn start_campaign(&mut self, _name: &str) -> Result<(), AssetError> {
        self.next_campaign()?;

        // println!("index: {:?}", self.campaign_index);

        /*
        tracing::info!("Starting campaign: {name}");

        let Some(campaign_def) = self
            .campaign_defs
            .campaign_defs
            .iter()
            .find(|c| c.base_name.eq_ignore_ascii_case(name))
        else {
            return Err(AssetError::Custom(
                PathBuf::new(),
                String::from("Campaign not found!"),
            ));
        };

        let sim = SimWorld::new(campaign_def)?;

        self.window_manager.clear();
        self.window_renderer.set_ui_mode(UiMode::Dynamic);
        self.world_layer = Some(WorldLayer::new(self.surface_size, self.surface_format, sim));
        self.spawn_game_ui()?;
        */

        Ok(())
    }

    /// Mirrors the original engine's `Spawn_Game_UI` (`0x004dde00`), which the
    /// `Big_Switch` campaign-start events call right after constructing the
    /// terrain window. The original creates Window_Bottom_Bar,
    /// Window_Inventory_Bar, and Window_Command_Pad — only the first is wired
    /// up here so far.
    fn spawn_game_ui(&mut self) -> Result<(), AssetError> {
        let bottom_bar_window = new_bottombar_window(self.window_renderer.ui_size().as_ivec2())?;
        self.window_manager.push(bottom_bar_window);
        Ok(())
    }
}

/// Clears the swapchain target when no native world layer is present.
fn clear_render_target(render_context: &mut RenderContext, render_target: &RenderTarget) {
    render_context
        .encoder
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("game_state_surface_clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &render_target.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
}
