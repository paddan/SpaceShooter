//! Leash steering: the pure math of the orders and the systems that apply it.
use super::{
    DODGE_LOOKAHEAD, DODGE_RADIUS, EnemyOrders, FLANK, Group, LEASH, LEASH_SPEED, Leash, Scripted,
};
use crate::ai::orders::{Order, Target};
use crate::boss::{Boss, sandworm::BossPart};
use crate::combat::{Bullet, Faction};
use crate::core::{Collider, InPlane, PLAY_HALF_H, PLAY_HALF_W, PlanePos};
use crate::enemies::{Enemy, EnemyBehaviour, Leaper, PathDef, SwarmMember, path_pos};
use crate::flock::{FlockLeader, FlockMember, Scattered};
use crate::hunters::{Locust, Poacher, Stooper};
use crate::mechanics::wingmen::Wingman;
use crate::player::Player;
use crate::tactics::Dasher;
use bevy::prelude::*;
use std::collections::HashMap;

/// The ship, or with `Target::Wingman` the wingman nearest `from` when there
/// is one.
pub(crate) fn pick_target(target: Target, from: Vec2, ship: Option<Vec2>, wingmen: &[Vec2]) -> Option<Vec2> {
    if target == Target::Wingman
        && let Some(wingman) = wingmen
            .iter()
            .copied()
            .min_by(|a, b| a.distance_squared(from).total_cmp(&b.distance_squared(from)))
    {
        return Some(wingman);
    }
    ship
}

/// The offset an order wants for a group at `anchor` (its path position).
/// `dodge` is the vertical direction away from a shot about to hit.
pub(crate) fn wanted_offset(
    order: Order,
    anchor: Vec2,
    target: Vec2,
    reach: f32,
    high: bool,
    dodge: Option<f32>,
) -> Vec2 {
    let flank = |above: bool| Vec2::new(0., target.y + if above { FLANK } else { -FLANK } - anchor.y);
    let sidestep = dodge.map_or(Vec2::ZERO, |sign| Vec2::new(0., sign * reach));
    match order {
        Order::Follow => Vec2::ZERO,
        Order::Press => (target - anchor).clamp_length_max(reach),
        Order::FlankHigh => flank(true),
        Order::FlankLow => flank(false),
        Order::Pincer => flank(high),
        Order::Hold => Vec2::new(reach, 0.) + sidestep,
        Order::Evade => sidestep,
    }
}

/// Moves `current` towards `wanted` (kept within `reach`) by at most
/// `LEASH_SPEED * dt`. The result never exceeds `LEASH`; when `reach` drops
/// below the current length the offset eases in at the capped speed.
pub(crate) fn step_offset(current: Vec2, wanted: Vec2, reach: f32, dt: f32) -> Vec2 {
    let step = LEASH_SPEED * dt;
    let wanted = wanted.clamp_length_max(reach);
    let to = wanted - current;
    let next = if to.length() <= step { wanted } else { current + to.normalize() * step };
    next.clamp_length_max(reach.max(current.length()).min(LEASH))
}

/// The vertical direction (+1 up, -1 down) away from the first player shot
/// (position, velocity) that passes within `DODGE_RADIUS + radius` of
/// `anchor` in the next `DODGE_LOOKAHEAD` seconds.
pub(crate) fn dodge(anchor: Vec2, radius: f32, shots: &[(Vec2, Vec2)]) -> Option<f32> {
    shots.iter().find_map(|&(pos, vel)| {
        let rel = pos - anchor;
        let t = if vel.length_squared() > 1e-6 {
            (-rel.dot(vel) / vel.length_squared()).clamp(0., DODGE_LOOKAHEAD)
        } else {
            0.
        };
        let closest = rel + vel * t;
        (closest.length() < DODGE_RADIUS + radius).then(|| if closest.y > 0. { -1. } else { 1. })
    })
}

/// Clamps the moved position to the playfield, but never further out than the
/// script itself puts the enemy.
pub(crate) fn keep_in_field(path: Vec2, moved: Vec2, radius: f32) -> Vec2 {
    let axis = |path: f32, moved: f32, half: f32| {
        moved.clamp(path.min(-half + radius), path.max(half - radius))
    };
    Vec2::new(axis(path.x, moved.x, PLAY_HALF_W), axis(path.y, moved.y, PLAY_HALF_H))
}

type Controllable = (
    With<Enemy>,
    With<InPlane>,
    Without<Leash>,
    (Without<Boss>, Without<BossPart>, Without<Dasher>, Without<Locust>),
    (Without<Stooper>, Without<Poacher>, Without<Leaper>, Without<Scripted>, Without<Scattered>),
);

/// Gives every controllable enemy a leash and takes it from scattered ones.
pub(crate) fn leash_enemies(
    mut commands: Commands,
    fresh: Query<(Entity, &EnemyBehaviour), Controllable>,
    scattered: Query<Entity, (With<Leash>, With<Scattered>)>,
) {
    for (entity, behaviour) in &fresh {
        if !matches!(behaviour.path, PathDef::Ground { .. } | PathDef::Submerge { .. }) {
            commands.entity(entity).insert(Leash::default());
        }
    }
    for entity in &scattered {
        commands.entity(entity).remove::<Leash>();
    }
}

/// Takes every leash back once the commander is gone.
pub(crate) fn release_leashes(mut commands: Commands, leashed: Query<Entity, With<Leash>>) {
    for entity in &leashed {
        commands.entity(entity).remove::<Leash>();
    }
}

/// The group an enemy moves with: its flock (leader or member), its swarm
/// wave or itself alone.
pub(crate) fn group_of(
    entity: Entity,
    flock: Option<&FlockMember>,
    leader: Option<&FlockLeader>,
    swarm: Option<&SwarmMember>,
) -> Group {
    match (flock, leader, swarm) {
        (Some(member), _, _) => Group::Flock(member.flock),
        (None, Some(leader), _) => Group::Flock(leader.0),
        (None, None, Some(SwarmMember(id))) => Group::Swarm(*id),
        _ => Group::Solo(entity),
    }
}

#[derive(Default)]
struct Crowd {
    sum: Vec2,
    count: f32,
    /// The latest assignment (index in `orders`, order) over all members.
    order: Option<(usize, Order)>,
    radius: f32,
}

/// Moves every leash towards what its group's order wants.
pub(crate) fn steer(
    time: Res<Time<Fixed>>,
    orders: Res<EnemyOrders>,
    players: Query<&PlanePos, With<Player>>,
    wingmen: Query<&PlanePos, With<Wingman>>,
    bullets: Query<(&Bullet, &PlanePos)>,
    mut enemies: Query<(
        Entity,
        &Enemy,
        &EnemyBehaviour,
        &Collider,
        &mut Leash,
        Option<&FlockMember>,
        Option<&FlockLeader>,
        Option<&SwarmMember>,
    )>,
) {
    let dt = time.delta_secs();
    let orders = &orders.0;
    let reach = LEASH * orders.aggression;
    let ship = players.iter().next().map(|p| p.curr);
    let wingmen: Vec<Vec2> = wingmen.iter().map(|p| p.curr).collect();
    let shots: Vec<(Vec2, Vec2)> = bullets
        .iter()
        .filter(|(bullet, _)| bullet.faction == Faction::Player)
        .map(|(bullet, pos)| (pos.curr, bullet.vel))
        .collect();
    let mut crowds: HashMap<Group, Crowd> = HashMap::new();
    for (entity, enemy, behaviour, collider, _, flock, leader, swarm) in &enemies {
        let crowd = crowds.entry(group_of(entity, flock, leader, swarm)).or_default();
        // `advance_enemies` ages the enemy right after this runs.
        crowd.sum += path_pos(&behaviour.path, enemy.spawn, enemy.age + dt).0;
        crowd.count += 1.;
        crowd.radius = crowd.radius.max(collider.radius);
        if let Some(i) = orders.assignment_index(&entity.to_bits().to_string(), &enemy.def_id)
            && crowd.order.is_none_or(|(latest, _)| i > latest)
        {
            crowd.order = Some((i, orders.orders[i].order));
        }
    }

    let wanted: HashMap<Group, Vec2> = crowds
        .into_iter()
        .map(|(group, crowd)| {
            let anchor = crowd.sum / crowd.count;
            let order = crowd.order.map_or(orders.default, |(_, order)| order);
            let dodging = matches!(order, Order::Hold | Order::Evade)
                .then(|| dodge(anchor, crowd.radius, &shots))
                .flatten();
            let offset = match pick_target(orders.target, anchor, ship, &wingmen) {
                Some(target) => wanted_offset(order, anchor, target, reach, group.high(), dodging),
                // Nothing to steer towards: only the orders that need no target act.
                None => wanted_offset(order, anchor, anchor, reach, group.high(), dodging)
                    * Vec2::new(1., f32::from(matches!(order, Order::Hold | Order::Evade))),
            };
            (group, offset)
        })
        .collect();

    for (entity, _, _, _, mut leash, flock, leader, swarm) in &mut enemies {
        let goal = wanted[&group_of(entity, flock, leader, swarm)];
        leash.offset = step_offset(leash.offset, goal, reach, dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::orders::Orders;

    #[test]
    fn offsets_stay_on_the_leash_and_move_at_capped_speed() {
        let reach = LEASH * 0.5;
        let mut o = Vec2::ZERO;
        for _ in 0..600 {
            o = step_offset(o, Vec2::new(-20., 9.), reach, 1. / 120.);
        }
        assert!((o.length() - reach).abs() < 1e-4);
        let one = step_offset(Vec2::ZERO, Vec2::new(0., 3.), LEASH, 1. / 120.);
        assert!((one.length() - LEASH_SPEED / 120.).abs() < 1e-5);
        assert_eq!(step_offset(Vec2::new(1., 0.), Vec2::new(1., 0.), LEASH, 0.1), Vec2::new(1., 0.));
    }

    #[test]
    fn lowering_aggression_eases_offsets_in() {
        let dt = 1. / 120.;
        let reach = LEASH * 0.5;
        let mut o = Vec2::new(LEASH, 0.);
        let mut t = 0.;
        while t < 0.3 + 1e-3 {
            let next = step_offset(o, Vec2::new(LEASH, 0.), reach, dt);
            assert!(next.distance(o) <= LEASH_SPEED * dt + 1e-5, "{o:?} -> {next:?}");
            assert!(next.length() <= LEASH + 1e-5);
            o = next;
            t += dt;
        }
        assert!(o.length() <= reach + 1e-4, "{o:?}");
    }

    #[test]
    fn a_group_takes_the_latest_assignment_of_any_member() {
        use crate::ai::orders::Assignment;
        let a = |who: &str, order| Assignment { who: who.into(), order };
        let orders = Orders {
            orders: vec![a("flyer", Order::Hold), a("7", Order::Press), a("leader", Order::Evade)],
            ..Orders::default()
        };
        assert_eq!(orders.assignment_index("7", "flyer"), Some(1));
        assert_eq!(orders.assignment_index("8", "Leader"), Some(2));
        assert_eq!(orders.assignment_index("9", "other"), None);
    }

    #[test]
    fn orders_want_the_offsets_the_spec_names() {
        let (anchor, ship) = (Vec2::new(8., 0.), Vec2::new(-10., 2.));
        assert_eq!(wanted_offset(Order::Follow, anchor, ship, LEASH, true, None), Vec2::ZERO);
        assert!(
            (wanted_offset(Order::Press, anchor, ship, LEASH, true, None)
                - (ship - anchor).clamp_length_max(LEASH))
            .length()
                < 1e-5
        );
        assert_eq!(wanted_offset(Order::FlankHigh, anchor, ship, LEASH, true, None), Vec2::new(0., 5.));
        assert_eq!(wanted_offset(Order::FlankLow, anchor, ship, LEASH, true, None), Vec2::new(0., -1.));
        assert_eq!(wanted_offset(Order::Pincer, anchor, ship, LEASH, false, None), Vec2::new(0., -1.));
        assert_eq!(wanted_offset(Order::Hold, anchor, ship, LEASH, true, None), Vec2::new(LEASH, 0.));
        assert_eq!(wanted_offset(Order::Evade, anchor, ship, LEASH, true, Some(-1.)), Vec2::new(0., -LEASH));
    }

    #[test]
    fn only_shots_on_a_collision_course_are_dodged() {
        let shot_below = [(Vec2::new(2., -0.3), Vec2::new(20., 0.))];
        assert_eq!(dodge(Vec2::new(8., 0.), 0.5, &shot_below), Some(1.));
        assert_eq!(dodge(Vec2::new(8., 0.), 0.5, &[(Vec2::new(2., -5.), Vec2::new(20., 0.))]), None);
        assert_eq!(
            dodge(Vec2::new(8., 0.), 0.5, &[(Vec2::new(-4., 0.), Vec2::new(20., 0.))]),
            None,
            "too far for 0.4 s"
        );
    }

    #[test]
    fn offsets_never_take_an_enemy_further_out_than_its_script() {
        let r = 0.5;
        // Entering from the right with `hold`: x may not grow beyond the path's own x.
        assert_eq!(keep_in_field(Vec2::new(18., 0.), Vec2::new(21., 0.), r).x, 18.);
        // On screen, `hold` stops at the right edge minus the radius.
        assert_eq!(keep_in_field(Vec2::new(14., 0.), Vec2::new(17., 0.), r).x, PLAY_HALF_W - r);
        // Pulling in from outside is allowed.
        assert_eq!(keep_in_field(Vec2::new(18., 0.), Vec2::new(15., 0.), r).x, 15.);
        assert_eq!(keep_in_field(Vec2::new(0., 8.), Vec2::new(0., 11.), r).y, PLAY_HALF_H - r);
    }

    #[test]
    fn a_wingman_is_picked_only_when_asked_for_and_present() {
        let (from, ship, wing) = (Vec2::new(5., 0.), Vec2::new(-10., 0.), [Vec2::new(-4., 1.), Vec2::new(-12., 0.)]);
        assert_eq!(pick_target(Target::Ship, from, Some(ship), &wing), Some(ship));
        assert_eq!(pick_target(Target::Wingman, from, Some(ship), &wing), Some(wing[0]));
        assert_eq!(pick_target(Target::Wingman, from, Some(ship), &[]), Some(ship));
        assert_eq!(pick_target(Target::Wingman, from, None, &[]), None);
    }

    use crate::enemies::{EnemyDef, spawn_enemy};
    use crate::state::AppState;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::state::app::StatesPlugin;
    use std::time::Duration;

    const STEP: f32 = 1. / 120.;

    fn app(orders: Orders) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Playing);
        app.update();
        app.insert_resource(EnemyOrders(orders));
        app
    }

    fn press() -> Orders {
        Orders { default: Order::Press, aggression: 1., ..Orders::default() }
    }

    fn tick(app: &mut App) {
        app.world_mut().resource_mut::<Time<Fixed>>().advance_by(Duration::from_secs_f32(STEP));
        app.world_mut().run_schedule(FixedUpdate);
    }

    fn put_ship(app: &mut App, at: Vec2) {
        let ship = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
        app.world_mut().entity_mut(ship).insert(crate::combat::Invulnerable { secs: 100. });
        app.world_mut().get_mut::<PlanePos>(ship).unwrap().set(at);
    }

    fn def(path: PathDef) -> EnemyDef {
        EnemyDef {
            hp: 1,
            radius: 0.5,
            score: 100,
            path,
            fire: None,
            drop: None,
            model: "enemy_drone".to_string(),
            captive: None,
            leap: None,
            dash: None,
            split: None,
            scale: 1.,
            tint: None,
            locust: None,
            stoop: None,
            snipe: None,
        }
    }

    fn straight() -> PathDef {
        PathDef::Straight { vel: Vec2::new(-1., 0.) }
    }

    fn spawn(app: &mut App, def: EnemyDef, at: Vec2) -> Entity {
        app.world_mut()
            .run_system_once(move |mut commands: Commands| spawn_enemy(&mut commands, "test", &def, at))
            .unwrap()
    }

    #[test]
    fn controllable_enemies_get_a_leash_and_set_pieces_do_not() {
        let mut app = app(press());
        put_ship(&mut app, Vec2::new(-10., 2.));
        let at = Vec2::new(8., 0.);
        let plain = spawn(&mut app, def(straight()), at);
        let mut set_pieces = vec![
            spawn(&mut app, EnemyDef { dash: Some(crate::tactics::DashDef { after: 5., windup: 1., speed: 5. }), ..def(straight()) }, at),
            spawn(&mut app, EnemyDef { locust: Some(crate::hunters::LocustDef { speed: 3., turn: 1., chase: 5., cloud: 2.5, lurk: None }), ..def(straight()) }, at),
            spawn(&mut app, EnemyDef { stoop: Some(crate::hunters::StoopDef { after: 5., windup: 1., speed: 5. }), ..def(straight()) }, at),
            spawn(&mut app, EnemyDef { snipe: Some(crate::hunters::SnipeDef { hide: 2., aim: 1., beam: 0.45, sink: 1.4 }), ..def(straight()) }, at),
            spawn(&mut app, EnemyDef { leap: Some(crate::enemies::LeapDef { reach: 2., height: 2., secs: 1., cooldown: 1. }), ..def(straight()) }, at),
            spawn(&mut app, def(PathDef::Ground { speed: 1. }), at),
        ];
        set_pieces.push(spawn(&mut app, def(PathDef::Submerge { speed: 1. }), at));
        let part = spawn(&mut app, def(straight()), at);
        app.world_mut().entity_mut(part).insert(BossPart);
        set_pieces.push(part);
        let scripted = spawn(&mut app, def(straight()), at);
        app.world_mut().entity_mut(scripted).insert(Scripted);
        let boss = spawn(&mut app, def(straight()), at);
        app.world_mut().entity_mut(boss).insert(Boss);
        set_pieces.extend([scripted, boss]);
        let diver = spawn(
            &mut app,
            def(PathDef::FromDepth { start_z: -5., arrive_secs: 0.5, then: Box::new(straight()) }),
            at,
        );
        for _ in 0..2 {
            tick(&mut app);
        }
        assert!(app.world().get::<Leash>(plain).is_some());
        for e in set_pieces {
            assert!(app.world().get::<Leash>(e).is_none(), "{e:?} must stay scripted");
        }
        assert!(app.world().get::<Leash>(diver).is_none(), "still out of the plane");
        for _ in 0..90 {
            tick(&mut app);
        }
        assert!(app.world().get::<Leash>(diver).is_some(), "controllable once it arrives");

        app.world_mut().entity_mut(plain).insert(Scattered);
        tick(&mut app);
        assert!(app.world().get::<Leash>(plain).is_none(), "scattered members lose their leash");
    }

    #[test]
    fn a_flock_moves_as_one() {
        let mut app = app(press());
        put_ship(&mut app, Vec2::new(-10., 2.));
        let member = |app: &mut App, y: f32| {
            let e = spawn(app, def(straight()), Vec2::new(8., y));
            app.world_mut().entity_mut(e).insert(FlockMember { flock: 7, seed: y });
            e
        };
        let flock: Vec<Entity> = [0., 1., -1.].map(|y| member(&mut app, y)).into();
        for _ in 0..120 {
            tick(&mut app);
        }
        let offsets: Vec<Vec2> = flock.iter().map(|e| app.world().get::<Leash>(*e).unwrap().offset).collect();
        assert!(offsets[0].length() > 1., "the flock moved: {offsets:?}");
        assert!(offsets.iter().all(|o| o.distance(offsets[0]) < 0.05), "{offsets:?}");

        for _ in 0..60 {
            tick(&mut app);
        }
        let late = member(&mut app, 0.5);
        tick(&mut app);
        tick(&mut app);
        let first = app.world().get::<Leash>(late).unwrap().offset;
        assert!(first.length() <= LEASH_SPEED * STEP * 2. + 1e-4, "no jump on joining: {first:?}");
    }

    fn spawn_as(app: &mut App, kind: &'static str, at: Vec2) -> Entity {
        let def = def(straight());
        app.world_mut()
            .run_system_once(move |mut commands: Commands| spawn_enemy(&mut commands, kind, &def, at))
            .unwrap()
    }

    /// A leader of its own kind plus two members, all from the same swarm wave.
    fn vee(app: &mut App) -> Vec<Entity> {
        let leader = spawn_as(app, "leader", Vec2::new(8., 0.));
        app.world_mut().entity_mut(leader).insert((FlockLeader(7), SwarmMember(2)));
        let mut all = vec![leader];
        for y in [1., -1.] {
            let m = spawn_as(app, "flyer", Vec2::new(9., y));
            app.world_mut().entity_mut(m).insert((FlockMember { flock: 7, seed: y }, SwarmMember(2)));
            all.push(m);
        }
        all
    }

    fn assert_one_offset(app: &mut App, flock: &[Entity]) {
        for _ in 0..120 {
            tick(app);
        }
        let offsets: Vec<Vec2> = flock.iter().map(|e| app.world().get::<Leash>(*e).unwrap().offset).collect();
        assert!(offsets[0].length() > 0.5, "the flock moved: {offsets:?}");
        assert!(offsets.iter().all(|o| o.distance(offsets[0]) < 0.05), "{offsets:?}");
    }

    #[test]
    fn a_leader_moves_with_its_flock_under_pincer() {
        let mut app = app(Orders { default: Order::Pincer, aggression: 1., ..Orders::default() });
        put_ship(&mut app, Vec2::new(-10., 2.));
        let flock = vee(&mut app);
        assert_one_offset(&mut app, &flock);
    }

    #[test]
    fn a_leader_named_by_kind_takes_its_flock_along() {
        use crate::ai::orders::Assignment;
        let orders = Orders {
            orders: vec![Assignment { who: "leader".into(), order: Order::Press }],
            aggression: 1.,
            ..Orders::default()
        };
        let mut app = app(orders);
        put_ship(&mut app, Vec2::new(-10., 2.));
        let flock = vee(&mut app);
        assert_one_offset(&mut app, &flock);
    }

    #[test]
    fn offset_is_applied_before_the_terrain_clamp() {
        use crate::level::data::TerrainDef;
        use crate::level::timeline::LevelClock;
        let orders = Orders { default: Order::FlankLow, aggression: 1., ..Orders::default() };
        let mut app = app(orders);
        app.insert_resource(crate::level::terrain::TerrainProfile::from_def(&TerrainDef {
            ground: vec![(-100., -2.), (100., -2.)],
            ceiling: vec![],
        }));
        app.insert_resource(LevelClock::default());
        let enemy = spawn(&mut app, def(PathDef::Straight { vel: Vec2::ZERO }), Vec2::new(5., 0.));
        let mut lowest = f32::MAX;
        for _ in 0..240 {
            put_ship(&mut app, Vec2::new(-5., -1.));
            tick(&mut app);
            lowest = lowest.min(app.world().get::<PlanePos>(enemy).unwrap().curr.y);
        }
        assert!(lowest >= -2. + 0.5 - 1e-2, "went into the floor: {lowest}");
        assert!(lowest < -1.4, "the flank never took effect: {lowest}");
    }

    #[test]
    fn removing_the_orders_releases_every_leash() {
        let mut app = app(press());
        put_ship(&mut app, Vec2::new(-10., 2.));
        for y in [0., 2.] {
            spawn(&mut app, def(straight()), Vec2::new(8., y));
        }
        tick(&mut app);
        tick(&mut app);
        assert_eq!(app.world_mut().query::<&Leash>().iter(app.world()).count(), 2);
        app.world_mut().remove_resource::<EnemyOrders>();
        tick(&mut app);
        assert_eq!(app.world_mut().query::<&Leash>().iter(app.world()).count(), 0);
    }
}
