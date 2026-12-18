use arqon_game::input::InputContext;
use arqon_game::runtime::{Entity, EntityId, InputFrame, RuntimeWorld};
use arqon_game::session::GameSession;
use arqon_game::snapshot::GameSnapshot;
use arqon_game::systems::{EventQueue, FrameContext, GameSystem, RuntimeEvent};
use serde_json::json;

fn main() -> Result<(), String> {
    println!("ARQON GAME RUNTIME — FOUNDATION CHECK");

    struct GenericCounter;
    impl GameSystem for GenericCounter {
        fn name(&self) -> &str { "example.counter" }

        fn update(
            &mut self,
            world: &mut RuntimeWorld,
            frame: &FrameContext<'_>,
            events: &mut EventQueue,
        ) -> Result<(), String> {
            if !frame.actions.was_pressed("action-a") {
                return Err("Expected mapped example.confirm action".into());
            }
            let id = world.entities().next().map(|entity| entity.id)
                .ok_or_else(|| "Expected example entity".to_string())?;
            let entity = world.entity_mut(id).ok_or_else(|| "Example entity disappeared".to_string())?;
            let ticks: u64 = entity.component("component-a")?.unwrap_or(0);
            entity.set_component("component-a", &(ticks + 1))?;
            events.publish(RuntimeEvent::new(
                "event-a",
                json!({ "frame": frame.frame }),
                frame.frame,
            )?)
        }
    }

    let mut game = GameSession::new();
    let scene = game.create_scene("scene-a")?;
    game.scenes.active_world_mut().ok_or_else(|| "Game session has no active scene".to_string())?
        .spawn(Entity::new(EntityId(0), "entity-a"))?;
    let mut controls = InputContext::new("context-a", 0)?;
    controls.bind_button("source-a", "action-a")?;
    game.input_map.register_context(controls)?;
    game.input_map.set_enabled("context-a", true)?;
    game.register_system(GenericCounter)?;
    assert_eq!(game.scenes.active_scene_id(), Some(scene));
    game.start()?;
    let input = InputFrame {
        buttons_pressed: vec!["source-a".into()],
        ..InputFrame::default()
    };
    assert!(game.advance(1.0 / 60.0, &input)?);
    let world = game.scenes.active_world().ok_or_else(|| "Game session has no active scene".to_string())?;
    let entity = world.entities().next().ok_or_else(|| "Expected example entity after the frame".to_string())?;
    let ticks: u64 = entity.component("component-a")?.ok_or_else(|| "Expected component-a after the frame".to_string())?;
    assert_eq!(ticks, 1);
    assert_eq!(game.events.len(), 1);

    let encoded = game.snapshot()?.encode()?;
    let decoded = GameSnapshot::decode(&encoded)?;
    game.restore_snapshot(decoded)?;
    assert_eq!(game.frame(), 1);
    assert_eq!(game.scenes.active_world().unwrap().len(), 1);
    println!("[PASS] generic GameSession; typed components; action mapping; scheduler; events; snapshots");

    // 7. Generic transform-aware collision detection integrated into GameSession.
    use arqon_game::physics::{Collider, ColliderGeometry, CollisionDetectionSystem, COLLIDER_COMPONENT};
    let mut collision_game = GameSession::new();
    collision_game.create_scene("scene-b")?;
    let collision_world = collision_game.scenes.active_world_mut()
        .ok_or_else(|| "Collision game has no active scene".to_string())?;
    let mut first = Entity::new(EntityId(0), "entity-b");
    first.set_component(COLLIDER_COMPONENT, &Collider {
        geometry: ColliderGeometry::Circle2 { radius: 4.0 },
        offset: [0.0; 3],
        sensor: true,
    })?;
    collision_world.spawn(first)?;
    let mut second = Entity::new(EntityId(0), "entity-c");
    second.transform.position = [6.0, 0.0, 0.0];
    second.set_component(COLLIDER_COMPONENT, &Collider::new(ColliderGeometry::Circle2 { radius: 4.0 }))?;
    collision_world.spawn(second)?;
    collision_game.register_system(CollisionDetectionSystem::default())?;
    collision_game.start()?;
    assert!(collision_game.advance(1.0 / 60.0, &InputFrame::default())?);
    let overlaps = collision_game.events.drain_kind("game.collision.overlap");
    assert_eq!(overlaps.len(), 1);
    assert_eq!(overlaps[0].payload["a"], 1);
    assert_eq!(overlaps[0].payload["b"], 2);
    assert_eq!(overlaps[0].payload["sensor"], true);
    println!("[PASS] transform-aware 2D colliders; integrated collision system; overlap events");


    // 8. Renderer-neutral extraction from the active Game scene.
    use arqon_game::render::{
        RenderPrimitive2D, Renderable2D, RENDERABLE_2D_COMPONENT,
    };
    let mut render_game = GameSession::new();
    render_game.create_scene("scene-c")?;
    let mut background = Entity::new(EntityId(0), "entity-d");
    background.set_component(RENDERABLE_2D_COMPONENT, &Renderable2D {
        visible: true,
        layer: -10,
        primitive: RenderPrimitive2D::Rect {
            width: 800.0, height: 600.0, color: "#202020".into(),
        },
    })?;
    render_game.scenes.active_world_mut().ok_or_else(|| "Render game has no active scene".to_string())?
        .spawn(background)?;
    let mut label = Entity::new(EntityId(0), "entity-e");
    label.transform.position = [24.0, 32.0, 0.0];
    label.set_component(RENDERABLE_2D_COMPONENT, &Renderable2D::new(
        RenderPrimitive2D::Text {
            value: "Text".into(), size: 28.0, color: "#ffffff".into(),
        },
    ))?;
    render_game.scenes.active_world_mut().ok_or_else(|| "Render game has no active scene".to_string())?
        .spawn(label)?;
    let render_frame = render_game.render_frame_2d()?;
    assert_eq!(render_frame.scene_name, "scene-c");
    assert_eq!(render_frame.items.len(), 2);
    assert_eq!(render_frame.items[0].layer, -10);
    assert_eq!(render_frame.items[1].entity_name, "entity-e");
    println!("[PASS] renderer-neutral 2D scene extraction; deterministic draw ordering");
    println!("ALL FOUNDATION CHECKS PASSED");
    Ok(())
}
