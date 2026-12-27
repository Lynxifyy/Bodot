//! Behavioural tests for `PhysicsServer2D`: gravity, resting contacts,
//! restitution, friction, layers, impulses, queries, areas and the ClassDB
//! surface. The server is a process-wide singleton, so every test holds
//! `TEST_LOCK` and resets it.

use super::shape::shape_type;
use super::*;
use bodot_core::object::{class_db, ObjectDb};
use std::sync::Mutex;

static TEST_LOCK: Mutex<()> = Mutex::new(());

fn key(name: &str) -> Variant {
    Variant::String(GString::from_utf8(name))
}

fn shape(kind: i64, fields: &[(&str, Variant)]) -> Rid {
    let dict = Dictionary::new();
    for (name, value) in fields {
        dict.insert(key(name), value.clone());
    }
    let data = ShapeData::from_variant(kind, &Variant::Dictionary(dict)).unwrap();
    physics_server().shapes.allocate(data)
}

fn circle(radius: real) -> Rid {
    shape(
        shape_type::CIRCLE,
        &[("radius", Variant::Float(radius as f64))],
    )
}

fn rectangle(width: real, height: real) -> Rid {
    shape(
        shape_type::RECTANGLE,
        &[("size", Variant::Vector2(Vector2::new(width, height)))],
    )
}

fn capsule(radius: real, height: real) -> Rid {
    shape(
        shape_type::CAPSULE,
        &[
            ("radius", Variant::Float(radius as f64)),
            ("height", Variant::Float(height as f64)),
        ],
    )
}

fn world_boundary(normal: Vector2, distance: real) -> Rid {
    shape(
        shape_type::WORLD_BOUNDARY,
        &[
            ("normal", Variant::Vector2(normal)),
            ("distance", Variant::Float(distance as f64)),
        ],
    )
}

fn concave(points: &[(real, real)]) -> Rid {
    let mut segments = Vec::new();
    for pair in points.chunks_exact(2) {
        segments.push(Vector2::new(pair[0].0, pair[0].1));
        segments.push(Vector2::new(pair[1].0, pair[1].1));
    }
    shape(
        shape_type::CONCAVE_POLYGON,
        &[(
            "segments",
            Variant::PackedVector2Array(bodot_core::variant::PackedVector2Array::from_slice(
                &segments,
            )),
        )],
    )
}

fn setup() -> (std::sync::MutexGuard<'static, ()>, Rid) {
    let guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    init_physics_2d_classes();
    reset_physics_server();
    let space = physics_server().spaces.allocate(Space::default());
    (guard, space)
}

fn add_body(space: Rid, mode: i64, position: Vector2, shape: Rid) -> Rid {
    let rid = physics_server().bodies.allocate(Body {
        mode,
        transform: Transform2D::new(0.0, position),
        space: Some(space),
        ..Body::default()
    });
    physics_server().bodies.with_mut(rid, |body| {
        body.shapes.push(ShapeInstance {
            shape,
            ..ShapeInstance::default()
        });
    });
    physics_server()
        .spaces
        .with_mut(space, |space| space.bodies.push(rid));
    rid
}

fn set_param(rid: Rid, index: usize, value: real) {
    physics_server()
        .bodies
        .with_mut(rid, |body| body.params[index] = value);
}

fn position(rid: Rid) -> Vector2 {
    body_snapshot(rid).unwrap().transform.get_origin()
}

fn velocity(rid: Rid) -> Vector2 {
    body_snapshot(rid).unwrap().linear_velocity
}

fn run(seconds: real) {
    let steps = (seconds * 60.0).round() as i32;
    for _ in 0..steps {
        space::step(1.0 / 60.0);
    }
}

#[test]
fn circle_comes_to_rest_on_a_static_floor() {
    let (_guard, space) = setup();
    let floor = add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 200.0),
        rectangle(400.0, 20.0),
    );
    let ball = add_body(
        space,
        body_mode::RIGID,
        Vector2::new(0.0, 100.0),
        circle(10.0),
    );
    run(2.0);
    let y = position(ball).y;
    assert!((y - 180.0).abs() < 2.0, "ball rested at y = {y}");
    assert!(velocity(ball).length() < 5.0);
    assert_eq!(position(floor), Vector2::new(0.0, 200.0));
}

#[test]
fn space_parameters_use_upstream_indices_and_defaults() {
    let (_guard, space) = setup();
    let params = space_snapshot(space).expect("space").params;
    assert_eq!(params[space_param::CONTACT_RECYCLE_RADIUS], 1.0);
    assert_eq!(params[space_param::CONTACT_MAX_SEPARATION], 1.5);
    assert_eq!(params[space_param::CONTACT_MAX_ALLOWED_PENETRATION], 0.3);
    assert_eq!(params[space_param::CONTACT_DEFAULT_BIAS], 0.8);
    assert_eq!(params[space_param::SOLVER_ITERATIONS], 16.0);
    assert_eq!(params[space_param::CONSTRAINT_DEFAULT_BIAS], 0.2);
}

#[test]
fn body_clear_shapes_does_not_free_the_shape_resource() {
    let (_guard, space) = setup();
    let shape = circle(10.0);
    let body = add_body(space, body_mode::RIGID, Vector2::ZERO, shape);
    let server = bodot_core::object::Object::new("PhysicsServer2D").expect("server");
    let mut server = server.lock().expect("server lock");
    methods::m_body_clear_shapes(&mut server, &[Variant::Rid(body)]).unwrap();
    assert!(physics_server().shapes.contains(shape));
    assert_eq!(
        physics_server()
            .bodies
            .with(body, |body| body.shapes.len())
            .unwrap_or(1),
        0
    );
}

#[test]
fn gravity_accelerates_a_free_body() {
    let (_guard, space) = setup();
    let ball = add_body(
        space,
        body_mode::RIGID,
        Vector2::new(0.0, 0.0),
        circle(10.0),
    );
    run(0.5);
    // 980 px/s^2 for half a second is ~245 px/s, 61 px of travel.
    assert!(velocity(ball).y > 240.0);
    assert!(position(ball).y > 60.0);
}

#[test]
fn bouncy_body_leaves_the_floor() {
    let (_guard, space) = setup();
    add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 200.0),
        rectangle(400.0, 20.0),
    );
    let ball = add_body(
        space,
        body_mode::RIGID,
        Vector2::new(0.0, 100.0),
        circle(10.0),
    );
    set_param(ball, body_param::BOUNCE, 0.9);
    let mut highest = 0.0f32;
    for _ in 0..180 {
        space::step(1.0 / 60.0);
        highest = highest.max(180.0 - position(ball).y);
    }
    assert!(highest > 20.0, "ball only rose {highest} px");
}

#[test]
fn friction_stops_a_sliding_box() {
    let (_guard, space) = setup();
    add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 200.0),
        rectangle(2000.0, 20.0),
    );
    let box_body = add_body(
        space,
        body_mode::RIGID,
        Vector2::new(0.0, 170.0),
        rectangle(40.0, 40.0),
    );
    physics_server().bodies.with_mut(box_body, |body| {
        body.linear_velocity = Vector2::new(300.0, 0.0);
        body.params[body_param::FRICTION] = 1.0;
    });
    run(1.0);
    assert!(
        velocity(box_body).x.abs() < 20.0,
        "box still sliding at {}",
        velocity(box_body).x
    );
}

#[test]
fn collision_masks_filter_contacts() {
    let (_guard, space) = setup();
    let floor = add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 200.0),
        rectangle(400.0, 20.0),
    );
    physics_server().bodies.with_mut(floor, |body| {
        body.layer = 1 << 1;
        body.mask = 1 << 1;
    });
    let ball = add_body(
        space,
        body_mode::RIGID,
        Vector2::new(0.0, 100.0),
        circle(10.0),
    );
    physics_server().bodies.with_mut(ball, |body| {
        body.layer = 1;
        body.mask = 1;
    });
    run(1.0);
    assert!(
        position(ball).y > 300.0,
        "masked pair collided at y = {}",
        position(ball).y
    );
}

#[test]
fn collision_exceptions_skip_the_pair() {
    let (_guard, space) = setup();
    let floor = add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 200.0),
        rectangle(400.0, 20.0),
    );
    let ball = add_body(
        space,
        body_mode::RIGID,
        Vector2::new(0.0, 100.0),
        circle(10.0),
    );
    physics_server()
        .bodies
        .with_mut(ball, |body| body.exceptions.push(floor.get_id()));
    run(1.0);
    assert!(position(ball).y > 300.0);
}

#[test]
fn kinematic_bodies_move_by_velocity_and_ignore_gravity() {
    let (_guard, space) = setup();
    let platform = add_body(
        space,
        body_mode::KINEMATIC,
        Vector2::new(0.0, 0.0),
        rectangle(100.0, 10.0),
    );
    physics_server().bodies.with_mut(platform, |body| {
        body.linear_velocity = Vector2::new(60.0, 0.0)
    });
    run(1.0);
    let origin = position(platform);
    assert!((origin.x - 60.0).abs() < 2.0, "x = {}", origin.x);
    assert!(origin.y.abs() < 0.01);
}

#[test]
fn impulses_change_linear_and_angular_velocity() {
    let (_guard, space) = setup();
    let body_rid = add_body(
        space,
        body_mode::RIGID,
        Vector2::new(0.0, 0.0),
        rectangle(20.0, 20.0),
    );
    set_param(body_rid, body_param::MASS, 2.0);
    let server_handle = Object::new("PhysicsServer2D").unwrap();
    m_body_apply_central_impulse(
        &mut server_handle.lock().unwrap(),
        &[
            Variant::Rid(body_rid),
            Variant::Vector2(Vector2::new(10.0, 0.0)),
        ],
    )
    .unwrap();
    assert!((velocity(body_rid).x - 5.0).abs() < 0.001);
    m_body_apply_impulse(
        &mut server_handle.lock().unwrap(),
        &[
            Variant::Rid(body_rid),
            Variant::Vector2(Vector2::new(0.0, 10.0)),
            Variant::Vector2(Vector2::new(10.0, 0.0)),
        ],
    )
    .unwrap();
    let spin = body_snapshot(body_rid).unwrap().angular_velocity;
    assert!(spin.abs() > 0.1, "angular velocity {spin}");
}

#[test]
fn body_state_roundtrips() {
    let (_guard, space) = setup();
    let body_rid = add_body(space, body_mode::RIGID, Vector2::new(1.0, 2.0), circle(5.0));
    let server_handle = Object::new("PhysicsServer2D").unwrap();
    let mut server = server_handle.lock().unwrap();
    let transform = Transform2D::new(0.5, Vector2::new(30.0, 40.0));
    m_body_set_state(
        &mut server,
        &[
            Variant::Rid(body_rid),
            Variant::Int(body_state::TRANSFORM),
            Variant::Transform2D(transform),
        ],
    )
    .unwrap();
    let read = m_body_get_state(
        &mut server,
        &[Variant::Rid(body_rid), Variant::Int(body_state::TRANSFORM)],
    )
    .unwrap();
    assert_eq!(read, Variant::Transform2D(transform));
    m_body_set_state(
        &mut server,
        &[
            Variant::Rid(body_rid),
            Variant::Int(body_state::LINEAR_VELOCITY),
            Variant::Vector2(Vector2::new(3.0, 4.0)),
        ],
    )
    .unwrap();
    assert_eq!(velocity(body_rid), Vector2::new(3.0, 4.0));
}

#[test]
fn ray_query_reports_the_closest_hit() {
    let (_guard, space) = setup();
    let ball = add_body(
        space,
        body_mode::STATIC,
        Vector2::new(50.0, 0.0),
        circle(10.0),
    );
    physics_server()
        .bodies
        .with_mut(ball, |body| body.object_id = 4242);
    let server_handle = Object::new("PhysicsServer2D").unwrap();
    let mut server = server_handle.lock().unwrap();
    let state = space::m_space_get_direct_state(&mut server, &[Variant::Rid(space)]).unwrap();
    let Variant::Object(state_id) = state else {
        panic!("no direct state");
    };
    let direct_handle = ObjectDb::get(bodot_core::object::ObjectId::from_raw(state_id)).unwrap();
    let mut direct = direct_handle.lock().unwrap();
    let parameters = Dictionary::new();
    parameters.insert(key("from"), Variant::Vector2(Vector2::new(0.0, 0.0)));
    parameters.insert(key("to"), Variant::Vector2(Vector2::new(100.0, 0.0)));
    let hit = space::m_intersect_ray(&mut direct, &[Variant::Dictionary(parameters)]).unwrap();
    let Variant::Dictionary(hit) = hit else {
        panic!("ray missed");
    };
    assert_eq!(hit.get(&key("collider_id")), Some(Variant::Int(4242)));
    let Some(Variant::Vector2(hit_position)) = hit.get(&key("position")) else {
        panic!("no position");
    };
    assert!((hit_position.x - 40.0).abs() < 0.5, "hit at {hit_position}");
    let Some(Variant::Vector2(normal)) = hit.get(&key("normal")) else {
        panic!("no normal");
    };
    assert!(normal.x < -0.9, "normal {normal}");
}

#[test]
fn point_and_shape_queries_find_the_body() {
    let (_guard, space) = setup();
    let ball = add_body(
        space,
        body_mode::STATIC,
        Vector2::new(50.0, 0.0),
        circle(10.0),
    );
    let server_handle = Object::new("PhysicsServer2D").unwrap();
    let mut server = server_handle.lock().unwrap();
    let state = space::m_space_get_direct_state(&mut server, &[Variant::Rid(space)]).unwrap();
    let Variant::Object(state_id) = state else {
        panic!("no direct state");
    };
    let direct_handle = ObjectDb::get(bodot_core::object::ObjectId::from_raw(state_id)).unwrap();
    let mut direct = direct_handle.lock().unwrap();
    let parameters = Dictionary::new();
    parameters.insert(key("position"), Variant::Vector2(Vector2::new(50.0, 0.0)));
    let found = space::m_intersect_point(&mut direct, &[Variant::Dictionary(parameters)]).unwrap();
    let Variant::Array(found) = found else {
        panic!("not an array");
    };
    assert_eq!(found.size(), 1);

    let parameters = Dictionary::new();
    parameters.insert(key("shape"), Variant::Rid(circle(5.0)));
    parameters.insert(
        key("transform"),
        Variant::Transform2D(Transform2D::new(0.0, Vector2::new(50.0, 0.0))),
    );
    let overlaps = space::m_intersect_shape(
        &mut direct,
        &[Variant::Dictionary(parameters), Variant::Int(8)],
    )
    .unwrap();
    let Variant::Array(overlaps) = overlaps else {
        panic!("not an array");
    };
    assert_eq!(overlaps.size(), 1);
    let Some(Variant::Dictionary(entry)) = overlaps.get(0) else {
        panic!("no entry");
    };
    assert_eq!(entry.get(&key("rid")), Some(Variant::Rid(ball)));
}

#[test]
fn area_reports_enter_and_exit() {
    let (_guard, space) = setup();
    let area = physics_server().areas.allocate(Area {
        space: Some(space),
        transform: Transform2D::new(0.0, Vector2::new(0.0, 0.0)),
        ..Area::default()
    });
    let area_shape = circle(50.0);
    physics_server().areas.with_mut(area, |area| {
        area.shapes.push(ShapeInstance {
            shape: area_shape,
            ..ShapeInstance::default()
        });
        area.object_id = 7;
    });
    physics_server()
        .spaces
        .with_mut(space, |space| space.areas.push(area));

    let events: std::sync::Arc<Mutex<Vec<i64>>> = std::sync::Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    let callback = Callable::custom(move |args| {
        if let Some(Variant::Int(status)) = args.first() {
            sink.lock().unwrap().push(*status);
        }
        Variant::Nil
    });
    physics_server()
        .areas
        .with_mut(area, |area| area.monitor_callback = Some(callback));

    let ball = add_body(
        space,
        body_mode::RIGID,
        Vector2::new(0.0, 0.0),
        circle(10.0),
    );
    physics_server()
        .bodies
        .with_mut(ball, |body| body.params[body_param::GRAVITY_SCALE] = 0.0);
    space::step(1.0 / 60.0);
    assert_eq!(*events.lock().unwrap(), vec![area_body_status::ADDED]);
    physics_server().bodies.with_mut(ball, |body| {
        body.transform = Transform2D::new(0.0, Vector2::new(500.0, 0.0));
    });
    space::step(1.0 / 60.0);
    assert_eq!(
        *events.lock().unwrap(),
        vec![area_body_status::ADDED, area_body_status::REMOVED]
    );
}

#[test]
fn world_boundary_stops_a_falling_circle() {
    let (_guard, space) = setup();
    let floor = add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 100.0),
        world_boundary(Vector2::new(0.0, 1.0), 100.0),
    );
    let _ = floor;
    let ball = add_body(
        space,
        body_mode::RIGID,
        Vector2::new(0.0, 0.0),
        circle(10.0),
    );
    run(1.5);
    let y = position(ball).y;
    assert!((y - 90.0).abs() < 2.0, "rested at {y}");
}

#[test]
fn capsule_rests_on_its_round_cap() {
    let (_guard, space) = setup();
    add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 200.0),
        rectangle(400.0, 20.0),
    );
    let body_rid = add_body(
        space,
        body_mode::RIGID,
        Vector2::new(0.0, 100.0),
        capsule(10.0, 60.0),
    );
    run(2.0);
    let y = position(body_rid).y;
    assert!((y - 160.0).abs() < 2.0, "capsule rested at {y}");
}

#[test]
fn concave_segments_support_a_box() {
    let (_guard, space) = setup();
    add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 0.0),
        concave(&[(-200.0, 190.0), (200.0, 190.0)]),
    );
    let box_body = add_body(
        space,
        body_mode::RIGID,
        Vector2::new(0.0, 100.0),
        rectangle(40.0, 40.0),
    );
    run(2.0);
    let y = position(box_body).y;
    assert!((y - 170.0).abs() < 2.0, "box rested at {y}");
}

#[test]
fn classdb_surface_accepts_calls_with_defaults() {
    let (_guard, _space) = setup();
    assert!(class_db().class_exists("PhysicsServer2D"));
    let server_handle = Object::new("PhysicsServer2D").unwrap();
    let mut server = server_handle.lock().unwrap();
    let space = server.call("space_create", &[]).unwrap();
    let Variant::Rid(space_rid) = space else {
        panic!("space_create did not return a RID");
    };
    let body = server.call("body_create", &[]).unwrap();
    let Variant::Rid(body_rid) = body else {
        panic!("body_create did not return a RID");
    };
    server
        .call(
            "body_set_space",
            &[Variant::Rid(body_rid), Variant::Rid(space_rid)],
        )
        .unwrap();
    server
        .call(
            "body_set_mode",
            &[Variant::Rid(body_rid), Variant::Int(body_mode::RIGID)],
        )
        .unwrap();
    let shape = server.call("circle_shape_create", &[]).unwrap();
    let Variant::Rid(shape_rid) = shape else {
        panic!("circle_shape_create did not return a RID");
    };
    let data = Dictionary::new();
    data.insert(key("radius"), Variant::Float(4.0));
    server
        .call(
            "shape_set_data",
            &[Variant::Rid(shape_rid), Variant::Dictionary(data)],
        )
        .unwrap();
    // `transform` and `disabled` default when only the shape is passed.
    server
        .call(
            "body_add_shape",
            &[Variant::Rid(body_rid), Variant::Rid(shape_rid)],
        )
        .unwrap();
    assert_eq!(
        server
            .call("body_get_shape_count", &[Variant::Rid(body_rid)])
            .unwrap(),
        Variant::Int(1)
    );
    assert_eq!(
        server
            .call("shape_get_type", &[Variant::Rid(shape_rid)])
            .unwrap(),
        Variant::Int(shape_type::CIRCLE)
    );
    let read = server
        .call("shape_get_data", &[Variant::Rid(shape_rid)])
        .unwrap();
    let Variant::Dictionary(read) = read else {
        panic!("shape_get_data did not return a dictionary");
    };
    assert_eq!(read.get(&key("radius")), Some(Variant::Float(4.0)));
    assert_eq!(
        server
            .call("body_get_space", &[Variant::Rid(body_rid)])
            .unwrap(),
        Variant::Rid(space_rid)
    );
    server.call("free_rid", &[Variant::Rid(space_rid)]).unwrap();
    assert!(!physics_server().spaces.contains(space_rid));
}

#[test]
fn pin_joint_keeps_the_anchor_together() {
    let (_guard, space) = setup();
    let anchor_body = add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 0.0),
        rectangle(10.0, 10.0),
    );
    let hanging = add_body(
        space,
        body_mode::RIGID,
        Vector2::new(0.0, 100.0),
        circle(5.0),
    );
    let joint = physics_server().joints.allocate(joints::Joint::default());
    let server_handle = Object::new("PhysicsServer2D").unwrap();
    let mut server = server_handle.lock().unwrap();
    server
        .call(
            "joint_make_pin",
            &[
                Variant::Rid(joint),
                Variant::Vector2(Vector2::new(0.0, 0.0)),
                Variant::Rid(anchor_body),
                Variant::Rid(hanging),
            ],
        )
        .unwrap();
    assert_eq!(
        server
            .call("joint_get_type", &[Variant::Rid(joint)])
            .unwrap(),
        Variant::Int(joints::joint_type::PIN)
    );
    drop(server);
    run(1.0);
    let origin = position(hanging);
    assert!(
        (origin.y - 100.0).abs() < 3.0,
        "pin let the body fall to {origin:?}"
    );
    assert!(origin.x.abs() < 3.0);
}

#[test]
fn damped_spring_pulls_a_body_back_to_rest_length() {
    let (_guard, space) = setup();
    let anchor_body = add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 0.0),
        circle(5.0),
    );
    let pulled = add_body(
        space,
        body_mode::RIGID,
        Vector2::new(100.0, 0.0),
        circle(5.0),
    );
    physics_server()
        .bodies
        .with_mut(pulled, |body| body.params[body_param::GRAVITY_SCALE] = 0.0);
    let joint = physics_server().joints.allocate(joints::Joint::default());
    let server_handle = Object::new("PhysicsServer2D").unwrap();
    let mut server = server_handle.lock().unwrap();
    server
        .call(
            "joint_make_damped_spring",
            &[
                Variant::Rid(joint),
                Variant::Vector2(Vector2::new(0.0, 0.0)),
                Variant::Vector2(Vector2::new(100.0, 0.0)),
                Variant::Rid(anchor_body),
                Variant::Rid(pulled),
            ],
        )
        .unwrap();
    server
        .call(
            "damped_spring_joint_set_param",
            &[
                Variant::Rid(joint),
                Variant::Int(joints::damped_spring_joint_param::REST_LENGTH as i64),
                Variant::Float(20.0),
            ],
        )
        .unwrap();
    drop(server);
    run(1.5);
    let distance = position(pulled).distance_to(position(anchor_body));
    assert!(distance < 40.0, "spring left the body at {distance}");
}

#[test]
fn groove_keeps_a_body_on_its_axis() {
    let (_guard, space) = setup();
    let rail = add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 0.0),
        rectangle(200.0, 10.0),
    );
    let slider = add_body(space, body_mode::RIGID, Vector2::new(0.0, 0.0), circle(5.0));
    physics_server().bodies.with_mut(slider, |body| {
        body.linear_velocity = Vector2::new(50.0, 0.0)
    });
    let joint = physics_server().joints.allocate(joints::Joint::default());
    let server_handle = Object::new("PhysicsServer2D").unwrap();
    let mut server = server_handle.lock().unwrap();
    server
        .call(
            "joint_make_groove",
            &[
                Variant::Rid(joint),
                Variant::Vector2(Vector2::new(-100.0, 0.0)),
                Variant::Vector2(Vector2::new(100.0, 0.0)),
                Variant::Vector2(Vector2::new(0.0, 0.0)),
                Variant::Rid(rail),
                Variant::Rid(slider),
            ],
        )
        .unwrap();
    drop(server);
    physics_server()
        .bodies
        .with_mut(slider, |body| body.params[body_param::GRAVITY_SCALE] = 1.0);
    run(0.5);
    let origin = position(slider);
    assert!(origin.x > 10.0, "slider did not move along the groove");
    assert!(origin.y.abs() < 2.0, "slider left the groove at {origin:?}");
}

#[test]
fn body_test_motion_stops_at_a_wall() {
    let (_guard, space) = setup();
    add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 100.0),
        rectangle(200.0, 20.0),
    );
    let ball = add_body(
        space,
        body_mode::RIGID,
        Vector2::new(0.0, 0.0),
        circle(10.0),
    );
    let parameters = Object::new("PhysicsTestMotionParameters2D").unwrap();
    let result = Object::new("PhysicsTestMotionResult2D").unwrap();
    {
        let mut parameters = parameters.lock().unwrap();
        let params = parameters.state_mut::<motion::MotionParameters>().unwrap();
        params.from = Transform2D::new(0.0, Vector2::new(0.0, 0.0));
        params.motion = Vector2::new(0.0, 200.0);
    }
    let server_handle = Object::new("PhysicsServer2D").unwrap();
    let mut server = server_handle.lock().unwrap();
    let parameters_id = parameters.lock().unwrap().get_instance_id().get_id();
    let result_id = result.lock().unwrap().get_instance_id().get_id();
    let hit = server
        .call(
            "body_test_motion",
            &[
                Variant::Rid(ball),
                Variant::Object(parameters_id),
                Variant::Object(result_id),
            ],
        )
        .unwrap();
    assert_eq!(hit, Variant::Bool(true));
    let result = result.lock().unwrap();
    let outcome = result.state::<motion::MotionResult>().unwrap();
    assert!(outcome.collided);
    assert!(
        (outcome.collision_point.y - 90.0).abs() < 2.0,
        "point {:?}",
        outcome.collision_point
    );
    assert!(outcome.safe_fraction < 1.0);
    assert!(outcome.remainder.y > 0.0);
}

#[test]
fn cast_motion_reports_safe_and_unsafe_fractions() {
    let (_guard, space) = setup();
    add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 50.0),
        rectangle(200.0, 10.0),
    );
    let server_handle = Object::new("PhysicsServer2D").unwrap();
    let mut server = server_handle.lock().unwrap();
    let state = space::m_space_get_direct_state(&mut server, &[Variant::Rid(space)]).unwrap();
    let Variant::Object(state_id) = state else {
        panic!("no direct state");
    };
    let direct_handle = ObjectDb::get(bodot_core::object::ObjectId::from_raw(state_id)).unwrap();
    let mut direct = direct_handle.lock().unwrap();
    let parameters = Dictionary::new();
    parameters.insert(key("shape"), Variant::Rid(circle(5.0)));
    parameters.insert(
        key("transform"),
        Variant::Transform2D(Transform2D::new(0.0, Vector2::new(0.0, 0.0))),
    );
    parameters.insert(key("motion"), Variant::Vector2(Vector2::new(0.0, 100.0)));
    let fractions = space::m_cast_motion(&mut direct, &[Variant::Dictionary(parameters)]).unwrap();
    let Variant::Array(fractions) = fractions else {
        panic!("not an array");
    };
    let Some(Variant::Float(safe)) = fractions.get(0) else {
        panic!("no safe fraction");
    };
    let Some(Variant::Float(unsafe_fraction)) = fractions.get(1) else {
        panic!("no unsafe fraction");
    };
    assert!((safe - 0.4).abs() < 0.05, "safe = {safe}");
    assert!(unsafe_fraction >= safe);
}

#[test]
fn contacts_are_reported_on_the_direct_body_state() {
    let (_guard, space) = setup();
    let floor = add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 200.0),
        rectangle(400.0, 20.0),
    );
    physics_server()
        .bodies
        .with_mut(floor, |body| body.object_id = 99);
    let ball = add_body(
        space,
        body_mode::RIGID,
        Vector2::new(0.0, 170.0),
        circle(10.0),
    );
    physics_server()
        .bodies
        .with_mut(ball, |body| body.max_contacts = 4);
    run(0.5);
    let server_handle = Object::new("PhysicsServer2D").unwrap();
    let mut server = server_handle.lock().unwrap();
    let state = space::m_body_get_direct_state(&mut server, &[Variant::Rid(ball)]).unwrap();
    let Variant::Object(state_id) = state else {
        panic!("no direct state");
    };
    let direct_handle = ObjectDb::get(bodot_core::object::ObjectId::from_raw(state_id)).unwrap();
    let mut direct = direct_handle.lock().unwrap();
    let count = space::m_state_contact_count(&mut direct, &[]).unwrap();
    let Variant::Int(count) = count else {
        panic!("no count");
    };
    assert!(count > 0, "no contacts recorded");
    assert_eq!(
        space::m_state_contact_collider_id(&mut direct, &[Variant::Int(0)]).unwrap(),
        Variant::Int(99)
    );
    let local = space::m_state_contact_local_position(&mut direct, &[Variant::Int(0)]).unwrap();
    let Variant::Vector2(local) = local else {
        panic!("no local position");
    };
    assert!((local.y - 10.0).abs() < 2.0, "local contact {local:?}");
}

#[test]
fn ccd_stops_a_fast_body_at_a_thin_floor() {
    let (_guard, space) = setup();
    add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 200.0),
        rectangle(400.0, 4.0),
    );
    let ball = add_body(space, body_mode::RIGID, Vector2::new(0.0, 0.0), circle(5.0));
    physics_server().bodies.with_mut(ball, |body| {
        body.linear_velocity = Vector2::new(0.0, 5000.0);
        body.ccd = ccd_mode::CAST_SHAPE;
        body.params[body_param::GRAVITY_SCALE] = 0.0;
    });
    run(0.5);
    let y = position(ball).y;
    assert!(y < 200.0, "ccd body tunnelled to {y}");
}

fn settle_hundred_circles() -> (Vec<Vector2>, Vec<real>) {
    let (_guard, space) = setup();
    add_body(
        space,
        body_mode::STATIC,
        Vector2::new(0.0, 200.0),
        rectangle(400.0, 20.0),
    );
    for side in [-1.0, 1.0] {
        add_body(
            space,
            body_mode::STATIC,
            Vector2::new(side * 190.0, 100.0),
            rectangle(20.0, 400.0),
        );
    }
    let mut circles = Vec::new();
    for row in 0..10 {
        for column in 0..10 {
            let body = add_body(
                space,
                body_mode::RIGID,
                Vector2::new(column as real * 30.0 - 135.0, 100.0 - row as real * 30.0),
                circle(10.0),
            );
            circles.push(body);
        }
    }
    run(10.0);
    let positions = circles.iter().map(|rid| position(*rid)).collect();
    let speeds = circles
        .iter()
        .map(|rid| {
            physics_server()
                .bodies
                .with(*rid, |body| body.linear_velocity.length())
                .unwrap_or(0.0)
        })
        .collect();
    (positions, speeds)
}

#[test]
fn hundred_circles_settle_deterministically() {
    let first = settle_hundred_circles();
    let deepest = first
        .0
        .iter()
        .map(|position| position.y)
        .fold(real::NEG_INFINITY, real::max);
    // The floor's top edge is y = 190 and the circles have radius 10, so a resting
    // centre sits at 180; anything past 182 has sunk more than 2 px into the slab.
    assert!(deepest < 182.0, "a circle sank into the floor: {deepest}");
    let slowest = first.1.iter().copied().fold(0.0, real::max);
    assert!(slowest < 5.0, "circles still moving at {slowest} px/s");
    let energy: real = first.1.iter().map(|speed| 0.5 * speed * speed).sum();
    assert!(energy < 1000.0, "pile still carries {energy} J");

    let second = settle_hundred_circles();
    for (a, b) in first.0.iter().zip(second.0.iter()) {
        assert_eq!(
            (a.x.to_bits(), a.y.to_bits()),
            (b.x.to_bits(), b.y.to_bits()),
            "settling must be bit-for-bit deterministic"
        );
    }
}
