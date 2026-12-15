use super::*;

#[derive(Component)]
pub(super) struct Preview;
#[derive(Component)]
pub(super) struct Thumbnail(Ship);
#[derive(Component)]
pub(super) enum Caption {
    Button,
    Name,
    Trait,
    Upgrade,
}

impl Caption {
    pub(super) fn line(&self, ship: Ship) -> String {
        let (passive, upgrade) = ship.description();
        match self {
            Self::Button => format!("Ship    <  {}  >", ship.name()),
            Self::Name => format!("{}   /   {}", ship.name().to_uppercase(), ship.weapon()),
            Self::Trait => passive.into(),
            Self::Upgrade => format!("LV 3 / 5    {upgrade}"),
        }
    }
}

fn choose(
    event: On<Activate>,
    cards: Query<&Thumbnail>,
    mut ship: ResMut<Ship>,
    ai: Res<super::super::ai::Editor>,
    mut sound: MessageWriter<SoundCue>,
) {
    if !ai.open
        && let Ok(card) = cards.get(event.entity)
    {
        *ship = card.0;
        sound.write(SoundCue::Menu);
    }
}

pub(super) fn spawn(root: &mut ChildSpawnerCommands, ship: Ship, server: Option<&AssetServer>) {
    root.spawn(Node {
        position_type: PositionType::Absolute,
        right: Val::Vw(6.),
        width: Val::Vw(48.),
        max_width: Val::Vh(95.),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: Val::VMin(1.4),
        ..default()
    })
    .with_children(|side| {
        side.spawn((
            Preview,
            ImageNode::new(ship.image(server)),
            Node {
                width: Val::Percent(96.),
                aspect_ratio: Some(16. / 9.),
                ..default()
            },
        ));
        side.spawn((
            Node {
                width: Val::Percent(100.),
                padding: UiRect::all(Val::VMin(2.)),
                row_gap: Val::VMin(0.7),
                flex_direction: FlexDirection::Column,
                border: UiRect::left(Val::Px(3.)),
                ..default()
            },
            BorderColor::all(SAND),
            BackgroundColor(Color::srgba(0.018, 0.028, 0.052, 0.89)),
        ))
        .with_children(|info| {
            for (caption, size, color) in [
                (Caption::Name, 2.7, SAND),
                (Caption::Trait, 1.95, TEXT),
                (Caption::Upgrade, 1.72, MUTED),
            ] {
                info.spawn((
                    Text::new(caption.line(ship)),
                    TextFont {
                        font_size: FontSize::VMin(size),
                        ..default()
                    },
                    TextColor(color),
                    caption,
                ));
            }
        });
        side.spawn(Node {
            width: Val::Percent(100.),
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        })
        .with_children(|row| {
            for craft in Ship::ALL {
                row.spawn((
                    Button,
                    Hovered::default(),
                    Thumbnail(craft),
                    Node {
                        width: Val::Percent(18.5),
                        aspect_ratio: Some(1.42),
                        border: UiRect::all(Val::Px(2.)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BorderColor::all(Color::NONE),
                    BackgroundColor(Color::srgba(0.025, 0.04, 0.07, 0.88)),
                ))
                .observe(choose)
                .with_child((
                    ImageNode::new(craft.image(server)),
                    Pickable::IGNORE,
                    Node {
                        width: Val::Percent(93.),
                        aspect_ratio: Some(16. / 9.),
                        ..default()
                    },
                ));
            }
        });
    });
}

pub(super) fn refresh(
    ship: Res<Ship>,
    server: Option<Res<AssetServer>>,
    mut images: Query<&mut ImageNode, With<Preview>>,
    mut labels: Query<(&Caption, &mut Text)>,
    mut cards: Query<(&Thumbnail, &Hovered, &mut BorderColor)>,
) {
    for (card, hovered, mut border) in &mut cards {
        border.set_if_neq(BorderColor::all(if card.0 == *ship {
            SAND
        } else if hovered.get() {
            TEXT
        } else {
            Color::srgba(0.9, 0.94, 1., 0.22)
        }));
    }
    if ship.is_changed() {
        for mut image in &mut images {
            image.image = ship.image(server.as_deref());
        }
        for (caption, mut text) in &mut labels {
            text.0 = caption.line(*ship);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::state::app::StatesPlugin;
    #[test]
    fn left_and_right_cycle_the_ship_without_changing_the_level() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.update();
        app.world_mut().resource_mut::<MenuSelection>().active = MenuChoice::Ship;
        for (key, wanted) in [
            (KeyCode::ArrowLeft, Ship::Dragonfly),
            (KeyCode::ArrowRight, Ship::Phoenix),
        ] {
            let w = app.world_mut();
            w.resource_mut::<ButtonInput<KeyCode>>().press(key);
            w.run_schedule(Update);
            assert_eq!(*app.world().resource::<Ship>(), wanted);
            assert_eq!(app.world().resource::<ChosenLevel>().0, 0);
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
        }
    }

    #[test]
    fn all_five_thumbnails_select_and_survive_launch() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, crate::GamePlugin));
        app.update();
        app.update();
        for ship in Ship::ALL {
            let w = app.world_mut();
            let entity = w
                .query::<(Entity, &Thumbnail)>()
                .iter(w)
                .find(|(_, card)| card.0 == ship)
                .unwrap()
                .0;
            w.trigger(Activate { entity });
            app.update();
            assert_eq!(*app.world().resource::<Ship>(), ship);
            assert_eq!(ship.moved(1).moved(-1), ship);
        }
        let w = app.world_mut();
        let start = w
            .query::<(Entity, &MenuChoice)>()
            .iter(w)
            .find(|(_, c)| **c == MenuChoice::Start)
            .unwrap()
            .0;
        w.trigger(Activate { entity: start });
        app.update();
        app.update();
        assert_eq!(*app.world().resource::<Ship>(), Ship::Dragonfly);
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Playing
        );
    }
}
