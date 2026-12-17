use arqon_game::{
    ItemAction, ItemDefinition, ItemEffect, ItemId, ItemRegistry,
    PropertyValue, TileCollision, TileDefinition,
    TileId, TileMap, TileRegistry,
    objects::{GameObjectDefinition, GameObjectId, GameObjectRegistry},
    world::{ChunkCoord, ChunkedTileWorld, PlatformerBody, PlatformerInput, PhysicsConfig, TerrainProfile},
};
use std::collections::BTreeMap;

fn main() -> Result<(), String> {
    println!("ARQON GAME RUNTIME — FOUNDATION CHECK");

    // 1. Game-defined materials and the bounded map's place/mine operations.
    let mut tiles = TileRegistry::new();
    let mut grass = TileDefinition::new(TileId(1), "grass");
    grass.tags = vec!["terrain".into(), "surface".into()];
    tiles.register(grass)?;

    let mut dirt = TileDefinition::new(TileId(2), "dirt");
    dirt.tags = vec!["terrain".into(), "soil".into()];
    tiles.register(dirt)?;

    let mut stone = TileDefinition::new(TileId(3), "stone");
    stone.collision = TileCollision::Solid;
    tiles.register(stone)?;

    let mut map = TileMap::new(8, 8, 16, TileId::AIR, &tiles)?;
    map.place(2, 3, TileId(2), &tiles)?;
    assert_eq!(map.mine(2, 3, &tiles)?, TileId(2));
    assert_eq!(map.get(2, 3), Some(TileId::AIR));
    map.place(2, 3, TileId(3), &tiles)?;
    assert_eq!(map.get(2, 3), Some(TileId(3)));
    map.validate(&tiles)?;
    println!("[PASS] custom tile registry; place/mine; map validation");

    // 2. Deterministic, on-demand chunk generation at negative coordinates.
    let terrain = TerrainProfile {
        seed: 0xA7C0_2026,
        base_surface_y: 20,
        surface_variation: 3,
        surface_tile: TileId(1),
        soil_tile: TileId(2),
        deep_tile: TileId(3),
        soil_depth: 5,
    };
    let mut world = ChunkedTileWorld::new(16, TileId::AIR, &tiles)?;
    let surface_y = terrain.surface_y(-1);
    assert_eq!(world.get_generated(-1, surface_y, &terrain, &tiles)?, TileId(1));
    assert_eq!(world.get_chunk(ChunkCoord { x: -1, y: 0 }).unwrap().tile_count(), 1024);

    world.set(-1, surface_y + 2, TileId(3), &tiles)?;
    world.generate_chunk(ChunkCoord { x: -1, y: 0 }, &terrain, &tiles)?;
    assert_eq!(world.get(-1, surface_y + 2), TileId(3));
    world.validate(&tiles)?;
    println!("[PASS] signed chunk coordinates; procedural terrain; persistent edits");

    // 3. Character gravity, floor collision, landing, and jumping.
    let mut physics_world = ChunkedTileWorld::new(16, TileId::AIR, &tiles)?;
    for x in 0..16 {
        physics_world.set(x, 10, TileId(3), &tiles)?;
    }
    let mut player = PlatformerBody::new(8.0 * 16.0, 80.0, 10.0, 12.0)?;
    let config = PhysicsConfig::default();

    for _ in 0..180 {
        player.step(
            &physics_world,
            &tiles,
            PlatformerInput::default(),
            config,
            1.0 / 60.0,
        )?;
    }
    assert!(player.grounded, "player did not land on the solid floor");
    assert!((player.y - 148.0).abs() < 0.1, "unexpected landing height: {}", player.y);

    player.step(
        &physics_world,
        &tiles,
        PlatformerInput { move_x: 1.0, jump: true },
        config,
        1.0 / 60.0,
    )?;
    assert!(player.velocity_y < 0.0, "jump did not apply upward velocity");
    assert!(player.velocity_x > 0.0, "horizontal movement did not accelerate");
    println!("[PASS] gravity; solid collision; landing; jump; horizontal movement");

    // 4. Extensible item metadata, tags, and multiple item actions.
    let mut potion = ItemDefinition::new(ItemId(100), "Field Potion");
    potion.tags = vec!["item.consumable".into(), "item.healing".into()];
    potion.stackable = true;
    potion.max_stack = 10;
    potion.properties.insert("rarity".into(), PropertyValue::Text("common".into()));
    potion.actions.push(ItemAction::Consume {
        effects: vec![ItemEffect::RestoreHealth { amount: 25.0 }],
        cooldown_seconds: 0.5,
    });
    let mut items = ItemRegistry::new();
    items.register(potion)?;
    assert!(items.get_by_name("field potion").unwrap().has_tag("ITEM.HEALING"));
    items.validate()?;
    println!("[PASS] item tags; typed properties; actions; item registry");

    // 5. Genre-neutral objects and custom component data.
    let mut beacon = GameObjectDefinition::new(GameObjectId(500), "Signal Beacon");
    beacon.tags = vec!["world.device".into(), "interactive".into()];
    beacon.properties.insert("active".into(), PropertyValue::Bool(true));
    beacon.components.insert(
        "game.power_source".into(),
        BTreeMap::from([("output".into(), PropertyValue::Number(12.5))]),
    );
    let mut objects = GameObjectRegistry::new();
    objects.register(beacon)?;
    assert!(objects.get_by_name("signal beacon").unwrap().has_tag("INTERACTIVE"));
    objects.validate()?;
    println!("[PASS] generic game objects; tags; custom components; object registry");


    // 6. Genre-neutral GameSession: scenes, typed components, mapped input,
    // scheduled systems, events and versioned generic snapshots.
    use arqon_game::input::InputContext;
    use arqon_game::runtime::{Entity, EntityId, InputFrame, RuntimeWorld};
    use arqon_game::session::GameSession;
    use arqon_game::snapshot::GameSnapshot;
    use arqon_game::systems::{EventQueue, FrameContext, GameSystem, RuntimeEvent};
    use serde_json::json;

    struct GenericCounter;
    impl GameSystem for GenericCounter {
        fn name(&self) -> &str { "example.counter" }

        fn update(
            &mut self,
            world: &mut RuntimeWorld,
            frame: &FrameContext<'_>,
            events: &mut EventQueue,
        ) -> Result<(), String> {
            if !frame.actions.was_pressed("example.confirm") {
                return Err("Expected mapped example.confirm action".into());
            }
            let id = world.entities().next().map(|entity| entity.id)
                .ok_or_else(|| "Expected example entity".to_string())?;
            let entity = world.entity_mut(id).unwrap();
            let ticks: u64 = entity.component("example.ticks")?.unwrap_or(0);
            entity.set_component("example.ticks", &(ticks + 1))?;
            events.publish(RuntimeEvent::new(
                "example.updated",
                json!({ "frame": frame.frame }),
                frame.frame,
            )?)
        }
    }

    let mut game = GameSession::new();
    let scene = game.create_scene("example-world")?;
    game.scenes.active_world_mut().unwrap().spawn(Entity::new(EntityId(0), "example-entity"))?;
    let mut controls = InputContext::new("example-controls", 0)?;
    controls.bind_button("host.enter", "example.confirm")?;
    game.input_map.register_context(controls)?;
    game.input_map.set_enabled("example-controls", true)?;
    game.register_system(GenericCounter)?;
    assert_eq!(game.scenes.active_scene_id(), Some(scene));
    game.start()?;
    let input = InputFrame {
        buttons_pressed: vec!["host.enter".into()],
        ..InputFrame::default()
    };
    assert!(game.advance(1.0 / 60.0, &input)?);
    let entity = game.scenes.active_world().unwrap().entities().next().unwrap();
    let ticks: u64 = entity.component("example.ticks")?.unwrap();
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
    collision_game.create_scene("collision-world")?;
    let collision_world = collision_game.scenes.active_world_mut().unwrap();
    let mut first = Entity::new(EntityId(0), "sensor");
    first.set_component(COLLIDER_COMPONENT, &Collider {
        geometry: ColliderGeometry::Circle2 { radius: 4.0 },
        offset: [0.0; 3],
        sensor: true,
    })?;
    collision_world.spawn(first)?;
    let mut second = Entity::new(EntityId(0), "target");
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
    render_game.create_scene("render-scene")?;
    let mut background = Entity::new(EntityId(0), "background");
    background.set_component(RENDERABLE_2D_COMPONENT, &Renderable2D {
        visible: true,
        layer: -10,
        primitive: RenderPrimitive2D::Rect {
            width: 800.0, height: 600.0, color: "#202020".into(),
        },
    })?;
    render_game.scenes.active_world_mut().unwrap().spawn(background)?;
    let mut label = Entity::new(EntityId(0), "title");
    label.transform.position = [24.0, 32.0, 0.0];
    label.set_component(RENDERABLE_2D_COMPONENT, &Renderable2D::new(
        RenderPrimitive2D::Text {
            value: "Arqon Game".into(), size: 28.0, color: "#ffffff".into(),
        },
    ))?;
    render_game.scenes.active_world_mut().unwrap().spawn(label)?;
    let render_frame = render_game.render_frame_2d()?;
    assert_eq!(render_frame.scene_name, "render-scene");
    assert_eq!(render_frame.items.len(), 2);
    assert_eq!(render_frame.items[0].layer, -10);
    assert_eq!(render_frame.items[1].entity_name, "title");
    println!("[PASS] renderer-neutral 2D scene extraction; deterministic draw ordering");
\n    println!("ALL FOUNDATION CHECKS PASSED");
    Ok(())
}
