use crate::camera::Camera2D;
use crate::runtime::{EntityId, Transform3D};
use crate::scenes::{Scene, SceneId};
use serde::{Deserialize, Serialize};

/// Stable component key for 2D render descriptions stored on generic entities.
pub const RENDERABLE_2D_COMPONENT: &str = "arqon.render2d";

/// A renderer-neutral 2D primitive. Graphics hosts translate these values into
/// their native drawing API; Game does not own a window or a rendering backend.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RenderPrimitive2D {
    Rect { width: f64, height: f64, color: String },
    Circle { radius: f64, color: String },
    Line { to: [f64; 2], width: f64, color: String },
    Text { value: String, size: f64, color: String },
    Image { url: String, width: f64, height: f64 },
    Sprite {
        url: String,
        source_x: f64,
        source_y: f64,
        source_width: f64,
        source_height: f64,
        width: f64,
        height: f64,
    },
    AnimatedSprite {
        url: String,
        frame_width: f64,
        frame_height: f64,
        frame_count: u32,
        fps: f64,
        width: f64,
        height: f64,
    },
    Tilemap {
        url: String,
        columns: u32,
        rows: u32,
        tile_size: f64,
        atlas_tile_size: u32,
        atlas_columns: u32,
        tiles: Vec<u32>,
    },
}

/// Opt-in visual component for an entity. Entities without this component are
/// intentionally absent from render extraction.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Renderable2D {
    #[serde(default)]
    pub visible: bool,
    #[serde(default)]
    pub layer: i32,
    pub primitive: RenderPrimitive2D,
}

impl Renderable2D {
    pub fn new(primitive: RenderPrimitive2D) -> Self {
        Self { visible: true, layer: 0, primitive }
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.visible {
            return Ok(());
        }
        match &self.primitive {
            RenderPrimitive2D::Rect { width, height, color } => {
                positive(*width, "rectangle width")?;
                positive(*height, "rectangle height")?;
                validate_color(color)?;
            }
            RenderPrimitive2D::Circle { radius, color } => {
                positive(*radius, "circle radius")?;
                validate_color(color)?;
            }
            RenderPrimitive2D::Line { to, width, color } => {
                if !to.iter().all(|value| value.is_finite() && value.abs() <= 1_000_000_000_000.0) {
                    return Err("Line endpoint coordinates must be finite and within +/- 1e12".into());
                }
                positive(*width, "line width")?;
                validate_color(color)?;
            }
            RenderPrimitive2D::Text { value, size, color } => {
                if value.len() > 16_384 {
                    return Err("Rendered text exceeds 16 KiB".into());
                }
                positive(*size, "text size")?;
                if *size > 512.0 {
                    return Err("Text size cannot exceed 512 logical pixels".into());
                }
                validate_color(color)?;
            }
            RenderPrimitive2D::Image { url, width, height } => {
                validate_asset_url(url)?;
                positive(*width, "image width")?;
                positive(*height, "image height")?;
            }
            RenderPrimitive2D::Sprite {
                url, source_x, source_y, source_width, source_height, width, height,
            } => {
                validate_asset_url(url)?;
                non_negative(*source_x, "sprite source X")?;
                non_negative(*source_y, "sprite source Y")?;
                positive(*source_width, "sprite source width")?;
                positive(*source_height, "sprite source height")?;
                positive(*width, "sprite width")?;
                positive(*height, "sprite height")?;
            }
            RenderPrimitive2D::AnimatedSprite {
                url, frame_width, frame_height, frame_count, fps, width, height,
            } => {
                validate_asset_url(url)?;
                positive(*frame_width, "animation frame width")?;
                positive(*frame_height, "animation frame height")?;
                if *frame_count == 0 || *frame_count > 65_536 {
                    return Err("Animation frame count must be between 1 and 65,536".into());
                }
                if !fps.is_finite() || !(1.0..=60.0).contains(fps) {
                    return Err("Animation FPS must be between 1 and 60".into());
                }
                positive(*width, "animated sprite width")?;
                positive(*height, "animated sprite height")?;
            }
            RenderPrimitive2D::Tilemap {
                url, columns, rows, tile_size, atlas_tile_size, atlas_columns, tiles,
            } => {
                validate_asset_url(url)?;
                if *columns == 0 || *rows == 0 || *columns > 256 || *rows > 256
                    || columns.saturating_mul(*rows) > 10_000 {
                    return Err("Tilemap dimensions must be 1..256 per axis and at most 10,000 cells".into());
                }
                if tiles.len() != (*columns as usize) * (*rows as usize) {
                    return Err("Tilemap data length must equal columns multiplied by rows".into());
                }
                positive(*tile_size, "tilemap tile size")?;
                if *atlas_tile_size == 0 || *atlas_tile_size > 65_536 || *atlas_columns == 0 || *atlas_columns > 4096 {
                    return Err("Tile atlas dimensions are outside the supported range".into());
                }
                for tile in tiles.iter().copied().filter(|tile| *tile != 0) {
                    let index = tile - 1;
                    let source_x = (index % *atlas_columns) as u64 * *atlas_tile_size as u64;
                    let source_y = (index / *atlas_columns) as u64 * *atlas_tile_size as u64;
                    if source_x + *atlas_tile_size as u64 > 65_536
                        || source_y + *atlas_tile_size as u64 > 65_536 {
                        return Err("Tilemap atlas source rectangle exceeds 65,536 pixels".into());
                    }
                }
            }
        }
        Ok(())
    }
}

fn positive(value: f64, label: &str) -> Result<(), String> {
    if !value.is_finite() || value <= 0.0 || value > 65_536.0 {
        return Err(format!("{label} must be finite and between 0 and 65,536"));
    }
    Ok(())
}

fn validate_color(color: &str) -> Result<(), String> {
    if color.trim().is_empty() || color.len() > 128 || color.contains('|') || color.chars().any(|character| character == '\n' || character == '\r') {
        return Err("Render color must contain 1 to 128 characters on one line".into());
    }
    Ok(())
}

fn non_negative(value: f64, label: &str) -> Result<(), String> {
    if !value.is_finite() || value < 0.0 || value > 65_536.0 {
        return Err(format!("{label} must be finite and between 0 and 65,536"));
    }
    Ok(())
}

fn validate_asset_url(url: &str) -> Result<(), String> {
    let allowed_scheme = url.starts_with("https://") || url.starts_with("http://");
    let allowed_relative = url.starts_with("./") || url.starts_with("assets/")
        || (url.starts_with('/') && !url.starts_with("//"));
    let has_unsafe_character = url.contains('|') || url.contains('\\')
        || url.chars().any(|character| character.is_control() || character.is_whitespace());
    if url.trim().is_empty() || url.len() > 2048 || has_unsafe_character
        || !(allowed_scheme || allowed_relative) {
        return Err("Image URL must be a valid HTTP(S) or local asset path of at most 2048 characters".into());
    }
    Ok(())
}

/// A 2D projection of an entity's generic 3D transform. The quaternion is
/// projected onto the XY plane; Z is retained as depth for host-side ordering.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct RenderTransform2D {
    pub position: [f64; 2],
    pub depth: f64,
    pub rotation_radians: f64,
    pub scale: [f64; 2],
}

impl RenderTransform2D {
    pub fn from_transform(transform: Transform3D) -> Result<Self, String> {
        transform.validate()?;
        let [x, y, z, w] = transform.rotation;
        let rotation_radians = (2.0 * (w * z + x * y))
            .atan2(1.0 - 2.0 * (y * y + z * z));
        let projected = Self {
            position: [transform.position[0], transform.position[1]],
            depth: transform.position[2],
            rotation_radians,
            scale: [transform.scale[0], transform.scale[1]],
        };
        projected.validate()?;
        Ok(projected)
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.position.iter().all(|value| value.is_finite() && value.abs() <= 1_000_000_000_000.0)
            || !self.depth.is_finite() || self.depth.abs() > 1_000_000_000_000.0
            || !self.rotation_radians.is_finite()
            || !self.scale.iter().all(|value| value.is_finite() && *value != 0.0 && value.abs() <= 1_000_000.0) {
            return Err("2D render transform exceeds finite coordinate/scale limits".into());
        }
        Ok(())
    }
}

/// One deterministic render item extracted from the active scene.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RenderItem2D {
    pub entity_id: EntityId,
    pub entity_name: String,
    pub layer: i32,
    pub transform: RenderTransform2D,
    pub primitive: RenderPrimitive2D,
}

/// Renderer-neutral description of one active scene's visible 2D content.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RenderFrame2D {
    pub scene_id: SceneId,
    pub scene_name: String,
    pub items: Vec<RenderItem2D>,
}

impl RenderFrame2D {
    pub const MAX_ITEMS: usize = 1_000_000;

    pub fn from_scene(scene: &Scene) -> Result<Self, String> {
        scene.world.validate()?;
        let mut items = Vec::new();
        for entity in scene.world.entities() {
            if !entity.active {
                continue;
            }
            let Some(component) = entity.components.get(RENDERABLE_2D_COMPONENT) else {
                continue;
            };
            let renderable: Renderable2D = serde_json::from_value(component.clone())
                .map_err(|error| format!("Invalid 2D render component on entity {}: {error}", entity.id.0))?;
            if !renderable.visible {
                continue;
            }
            renderable.validate().map_err(|error| {
                format!("Invalid 2D render component on entity {}: {error}", entity.id.0)
            })?;
            if items.len() >= Self::MAX_ITEMS {
                return Err("Render frame exceeds the 1,000,000 item safety limit".into());
            }
            items.push(RenderItem2D {
                entity_id: entity.id,
                entity_name: entity.name.clone(),
                layer: renderable.layer,
                transform: RenderTransform2D::from_transform(entity.transform)?,
                primitive: renderable.primitive,
            });
        }
        // Entity IDs are stable and unique within a world, providing a
        // deterministic tie-breaker for entities sharing the same layer.
        // Within a layer, lower depth is drawn first; entity ID is the stable tie-breaker.
        items.sort_by(|left, right| left.layer.cmp(&right.layer)
            .then_with(|| left.transform.depth.total_cmp(&right.transform.depth))
            .then(left.entity_id.cmp(&right.entity_id)));
        Ok(Self {
            scene_id: scene.id,
            scene_name: scene.name().to_string(),
            items,
        })
    }

    /// Extracts the active scene and projects world positions into viewport
    /// coordinates using the supplied camera. Entity rotation, scale, depth,
    /// layer, and stable ordering are preserved for the rendering host.
    pub fn from_scene_with_camera(scene: &Scene, camera: Camera2D) -> Result<Self, String> {
        camera.validate()?;
        let mut frame = Self::from_scene(scene)?;
        for item in &mut frame.items {
            let (screen_x, screen_y) = camera.world_to_screen(
                item.transform.position[0] as f32,
                item.transform.position[1] as f32,
            );
            if !screen_x.is_finite() || !screen_y.is_finite() {
                return Err(format!(
                    "Camera projection exceeded finite coordinates for entity {}",
                    item.entity_id.0
                ));
            }
            item.transform.position = [screen_x as f64, screen_y as f64];
        }
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{Entity, EntityId, RuntimeWorld};

    fn scene() -> Scene {
        Scene { id: SceneId(7), world: RuntimeWorld::new("render-test").unwrap() }
    }

    fn add_renderable(scene: &mut Scene, name: &str, layer: i32, primitive: RenderPrimitive2D) -> EntityId {
        let mut entity = Entity::new(EntityId(0), name);
        entity.set_component(RENDERABLE_2D_COMPONENT, &Renderable2D {
            visible: true, layer, primitive,
        }).unwrap();
        scene.world.spawn(entity).unwrap()
    }

    #[test]
    fn extracts_only_active_visible_entities_with_render_components() {
        let mut scene = scene();
        let visible = add_renderable(&mut scene, "visible", 0, RenderPrimitive2D::Circle {
            radius: 8.0, color: "#ffffff".into(),
        });
        let mut hidden = Entity::new(EntityId(0), "inactive");
        hidden.active = false;
        hidden.set_component(RENDERABLE_2D_COMPONENT, &Renderable2D::new(
            RenderPrimitive2D::Circle { radius: 4.0, color: "#ffffff".into() }
        )).unwrap();
        scene.world.spawn(hidden).unwrap();
        let mut invisible = Entity::new(EntityId(0), "invisible");
        invisible.set_component(RENDERABLE_2D_COMPONENT, &Renderable2D {
            visible: false, layer: 0,
            primitive: RenderPrimitive2D::Circle { radius: 4.0, color: "#ffffff".into() },
        }).unwrap();
        scene.world.spawn(invisible).unwrap();
        scene.world.spawn(Entity::new(EntityId(0), "logic-only")).unwrap();

        let frame = RenderFrame2D::from_scene(&scene).unwrap();
        assert_eq!(frame.items.len(), 1);
        assert_eq!(frame.items[0].entity_id, visible);
    }

    #[test]
    fn sorts_by_layer_then_depth_and_stable_entity_id() {
        let mut scene = scene();
        let first = add_renderable(&mut scene, "first", 2, RenderPrimitive2D::Rect {
            width: 10.0, height: 10.0, color: "#fff".into(),
        });
        let second = add_renderable(&mut scene, "second", -1, RenderPrimitive2D::Rect {
            width: 10.0, height: 10.0, color: "#fff".into(),
        });
        let third = add_renderable(&mut scene, "third", 2, RenderPrimitive2D::Rect {
            width: 10.0, height: 10.0, color: "#fff".into(),
        });
        scene.world.entity_mut(first).unwrap().transform.position[2] = 5.0;
        scene.world.entity_mut(third).unwrap().transform.position[2] = -1.0;
        let frame = RenderFrame2D::from_scene(&scene).unwrap();
        assert_eq!(frame.items.iter().map(|item| item.entity_id).collect::<Vec<_>>(),
            vec![second, third, first]);
    }

    #[test]
    fn projects_xy_transform_and_quaternion_rotation() {
        let transform = Transform3D {
            position: [12.0, -4.0, 9.0],
            rotation: [0.0, 0.0, std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2],
            scale: [2.0, 3.0, 1.0],
        };
        let projected = RenderTransform2D::from_transform(transform).unwrap();
        assert_eq!(projected.position, [12.0, -4.0]);
        assert_eq!(projected.depth, 9.0);
        assert!((projected.rotation_radians - std::f64::consts::FRAC_PI_2).abs() < 1e-10);
        assert_eq!(projected.scale, [2.0, 3.0]);
    }

    #[test]
    fn camera_projection_offsets_render_items_without_changing_world_order_or_shape() {
        let mut scene = scene();
        let first = add_renderable(&mut scene, "first", 0, RenderPrimitive2D::Rect {
            width: 10.0, height: 20.0, color: "#fff".into(),
        });
        let second = add_renderable(&mut scene, "second", 1, RenderPrimitive2D::Circle {
            radius: 5.0, color: "#fff".into(),
        });
        scene.world.entity_mut(first).unwrap().transform.position = [150.0, 90.0, 3.0];
        scene.world.entity_mut(second).unwrap().transform.position = [220.0, 140.0, 4.0];
        let camera = Camera2D {
            x: 100.0, y: 50.0, viewport_width: 800.0, viewport_height: 600.0,
            smoothing: 0.0,
        };

        let frame = RenderFrame2D::from_scene_with_camera(&scene, camera).unwrap();
        assert_eq!(frame.items.len(), 2);
        assert_eq!(frame.items[0].entity_id, first);
        assert_eq!(frame.items[0].transform.position, [50.0, 40.0]);
        assert_eq!(frame.items[0].transform.depth, 3.0);
        assert_eq!(frame.items[0].primitive, RenderPrimitive2D::Rect {
            width: 10.0, height: 20.0, color: "#fff".into(),
        });
        assert_eq!(frame.items[1].transform.position, [120.0, 90.0]);
    }

    #[test]
    fn camera_projection_rejects_invalid_camera_state() {
        let scene = scene();
        let camera = Camera2D {
            x: 0.0, y: 0.0, viewport_width: 0.0, viewport_height: 100.0,
            smoothing: 0.0,
        };
        assert!(RenderFrame2D::from_scene_with_camera(&scene, camera).is_err());
    }

    #[test]
    fn image_and_sprite_renderables_validate_asset_paths_and_dimensions() {
        let image = Renderable2D::new(RenderPrimitive2D::Image {
            url: "./assets/hero.png".into(), width: 64.0, height: 64.0,
        });
        assert!(image.validate().is_ok());

        let sprite = Renderable2D::new(RenderPrimitive2D::Sprite {
            url: "https://cdn.example.test/tiles.png".into(),
            source_x: 16.0, source_y: 32.0, source_width: 16.0, source_height: 16.0,
            width: 32.0, height: 32.0,
        });
        assert!(sprite.validate().is_ok());

        let invalid_url = Renderable2D::new(RenderPrimitive2D::Image {
            url: "javascript:alert(1)".into(), width: 64.0, height: 64.0,
        });
        assert!(invalid_url.validate().is_err());
        let protocol_relative = Renderable2D::new(RenderPrimitive2D::Image {
            url: "//example.test/image.png".into(), width: 64.0, height: 64.0,
        });
        assert!(protocol_relative.validate().is_err());

        let invalid_source = Renderable2D::new(RenderPrimitive2D::Sprite {
            url: "./assets/tiles.png".into(),
            source_x: -1.0, source_y: 0.0, source_width: 16.0, source_height: 16.0,
            width: 16.0, height: 16.0,
        });
        assert!(invalid_source.validate().is_err());
    }

    #[test]
    fn render_frame_extracts_tilemap_component() {
        let mut scene = scene();
        let entity_id = add_renderable(&mut scene, "map", -1, RenderPrimitive2D::Tilemap {
            url: "./assets/tiles.png".into(), columns: 2, rows: 2, tile_size: 32.0,
            atlas_tile_size: 16, atlas_columns: 4, tiles: vec![1, 0, 2, 3],
        });
        let frame = RenderFrame2D::from_scene(&scene).unwrap();
        assert_eq!(frame.items.len(), 1);
        assert_eq!(frame.items[0].entity_id, entity_id);
        assert!(matches!(frame.items[0].primitive, RenderPrimitive2D::Tilemap { columns: 2, rows: 2, .. }));
    }

    #[test]
    fn tilemap_renderables_validate_grid_and_atlas_references() {
        let valid = Renderable2D::new(RenderPrimitive2D::Tilemap {
            url: "./assets/tiles.png".into(), columns: 3, rows: 2, tile_size: 32.0,
            atlas_tile_size: 16, atlas_columns: 4,
            tiles: vec![1, 2, 0, 3, 4, 1],
        });
        assert!(valid.validate().is_ok());

        let invalid_length = Renderable2D::new(RenderPrimitive2D::Tilemap {
            url: "./assets/tiles.png".into(), columns: 3, rows: 2, tile_size: 32.0,
            atlas_tile_size: 16, atlas_columns: 4, tiles: vec![1, 2, 3],
        });
        assert!(invalid_length.validate().is_err());

        let invalid_atlas_index = Renderable2D::new(RenderPrimitive2D::Tilemap {
            url: "./assets/tiles.png".into(), columns: 1, rows: 1, tile_size: 32.0,
            atlas_tile_size: 16, atlas_columns: 1, tiles: vec![5000],
        });
        assert!(invalid_atlas_index.validate().is_err());
    }

    #[test]
    fn animated_sprite_renderables_validate_frame_timing_and_dimensions() {
        let valid = Renderable2D::new(RenderPrimitive2D::AnimatedSprite {
            url: "./assets/walk-cycle.svg".into(),
            frame_width: 16.0, frame_height: 16.0, frame_count: 4, fps: 8.0,
            width: 64.0, height: 64.0,
        });
        assert!(valid.validate().is_ok());

        let invalid_fps = Renderable2D::new(RenderPrimitive2D::AnimatedSprite {
            url: "./assets/walk-cycle.svg".into(),
            frame_width: 16.0, frame_height: 16.0, frame_count: 4, fps: 120.0,
            width: 64.0, height: 64.0,
        });
        assert!(invalid_fps.validate().is_err());

        let invalid_count = Renderable2D::new(RenderPrimitive2D::AnimatedSprite {
            url: "./assets/walk-cycle.svg".into(),
            frame_width: 16.0, frame_height: 16.0, frame_count: 0, fps: 8.0,
            width: 64.0, height: 64.0,
        });
        assert!(invalid_count.validate().is_err());
    }

    #[test]
    fn render_frame_extracts_animated_sprite_components() {
        let mut scene = scene();
        let entity_id = add_renderable(&mut scene, "animated", 0, RenderPrimitive2D::AnimatedSprite {
            url: "./assets/walk-cycle.png".into(),
            frame_width: 16.0, frame_height: 16.0, frame_count: 4, fps: 8.0,
            width: 64.0, height: 64.0,
        });
        let frame = RenderFrame2D::from_scene(&scene).unwrap();
        assert_eq!(frame.items.len(), 1);
        assert_eq!(frame.items[0].entity_id, entity_id);
        assert!(matches!(frame.items[0].primitive, RenderPrimitive2D::AnimatedSprite { frame_count: 4, .. }));
    }

    #[test]
    fn render_frame_extracts_image_and_sprite_components() {
        let mut scene = scene();
        let image_id = add_renderable(&mut scene, "background", -1, RenderPrimitive2D::Image {
            url: "./assets/background.png".into(), width: 640.0, height: 360.0,
        });
        let sprite_id = add_renderable(&mut scene, "hero", 1, RenderPrimitive2D::Sprite {
            url: "./assets/atlas.png".into(),
            source_x: 16.0, source_y: 0.0, source_width: 16.0, source_height: 16.0,
            width: 32.0, height: 32.0,
        });
        let frame = RenderFrame2D::from_scene(&scene).unwrap();
        assert_eq!(frame.items.len(), 2);
        assert_eq!(frame.items[0].entity_id, image_id);
        assert_eq!(frame.items[1].entity_id, sprite_id);
        assert!(matches!(frame.items[0].primitive, RenderPrimitive2D::Image { .. }));
        assert!(matches!(frame.items[1].primitive, RenderPrimitive2D::Sprite { .. }));
    }

    #[test]
    fn malformed_render_components_are_rejected() {
        let mut scene = scene();
        let mut entity = Entity::new(EntityId(0), "bad");
        entity.components.insert(RENDERABLE_2D_COMPONENT.into(), serde_json::json!({
            "visible": true, "layer": 0,
            "primitive": { "kind": "circle", "radius": -1.0, "color": "#fff" }
        }));
        scene.world.spawn(entity).unwrap();
        assert!(RenderFrame2D::from_scene(&scene).is_err());
    }

    #[test]
    fn render_frame_is_scoped_to_the_scene_passed_by_the_host() {
        let mut first = scene();
        add_renderable(&mut first, "first-scene", 0, RenderPrimitive2D::Text {
            value: "Hello".into(), size: 20.0, color: "#fff".into(),
        });
        let mut second = Scene { id: SceneId(8), world: RuntimeWorld::new("other").unwrap() };
        add_renderable(&mut second, "second-scene", 0, RenderPrimitive2D::Text {
            value: "World".into(), size: 20.0, color: "#fff".into(),
        });
        assert_eq!(RenderFrame2D::from_scene(&first).unwrap().scene_name, "render-test");
        assert_eq!(RenderFrame2D::from_scene(&second).unwrap().scene_name, "other");
    }
}
