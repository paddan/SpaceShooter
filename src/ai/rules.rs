//! Game rules for the model, built from the game's own constants so they stay current.
use crate::{
    combat::weapons::{
        FIRE_INTERVAL, HEAT_COOL_RATE, HEAT_PER_VOLLEY, HEAT_SLOWDOWN, MAX_WEAPON_LEVEL,
        OVERDRIVE_SECS, OVERHEAT_RECOVER, module_notes,
    },
    mechanics::{
        graze::{GRAZE_GAIN, GRAZE_METER_MAX, GRAZE_RADIUS, MULT_MAX, MULT_PER_GRAZE},
        lives::{MAX_LIVES, RESPAWN_INVULN_SECS, STARTING_LIVES},
        parry::{PARRY_ACTIVE_SECS, PARRY_COST, PARRY_RADIUS},
        perks::{
            COOLANT_HEAT_FACTOR, GRAZE_AMP_FACTOR, OVERCHARGE_PARRY_COST, Perk,
            SHIELD_RECHARGE_SECS,
        },
    },
};

fn perk_list(perks: &[Perk]) -> String {
    perks
        .iter()
        .map(|p| format!("{} ({})", p.name(), p.blurb()))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn rules() -> String {
    format!(
        "RULES. \
Lives: start {STARTING_LIVES}, max {MAX_LIVES}. A hit costs a life, resets the score multiplier to 1 \
and drops one weapon level unless surplus absorbs the loss; then {RESPAWN_INVULN_SECS} s of immunity (ship.immune_s). \
Weapon: levels 1-{MAX_WEAPON_LEVEL} (weapon_level). A Weapon pickup or ARSENAL adds a level; at the top it banks surplus \
and {OVERDRIVE_SECS} s of overdrive instead. Level 1 fires PULSE, level 2 adds TRIDENT, from level 3 you equip a pair of \
modules: loadouts lists the choices, loadout is the equipped one. Modules: {modules}. Heavy shots deal 2 damage and fly \
faster, but each heavy module slows the {FIRE_INTERVAL} s fire interval. \
Heat: each volley adds {HEAT_PER_VOLLEY} ({coolant} with COOLANT). Hot guns fire up to {slow}x slower. At 1 they lock \
(overheated) until cooled to {OVERHEAT_RECOVER}; heat drains {HEAT_COOL_RATE}/s only while not firing. \
Graze: an enemy bullet passing within {GRAZE_RADIUS} of the ship without hitting adds {GRAZE_GAIN} meter \
(x{GRAZE_AMP_FACTOR} with GRAZE AMP, max {GRAZE_METER_MAX}) and {MULT_PER_GRAZE} multiplier (max {MULT_MAX}). \
Parry: costs {PARRY_COST} meter ({OVERCHARGE_PARRY_COST} with OVERCHARGE); for {PARRY_ACTIVE_SECS} s enemy bullets within \
{PARRY_RADIUS} are reflected at enemies, with brief immunity. \
Score: kills award points times the multiplier and the difficulty's score factor. \
Difficulty (difficulty) is fixed for the run; it scales enemy numbers, health, bullet speed and fire rate. \
Lasers (lasers): poachers rise from the grass and aim a red sight from \
\"from\" to \"to\". Tracking follows the ship; Locked stops moving and fires after fires_in_s; Firing burns the whole \
line for about half a second and costs a life. The pilot sidesteps locked lines; do not hold an altitude on one, and kill \
poachers while they stand. \
Pickups drift left: Weapon adds a level, Graze fills the meter, ExtraLife adds a life. \
Gates: three perk badges with the same gate id drift in stacked top, middle and bottom; touching one takes it and \
removes the others. Lasting perks are kept for the run, but only the equipped one (perk, chosen from perks_owned) \
works: {lasting}. PLATING recharges in {SHIELD_RECHARGE_SECS} s (shield). Instant perks: {instant}.",
        modules = module_notes(),
        coolant = HEAT_PER_VOLLEY * COOLANT_HEAT_FACTOR,
        slow = 1. + HEAT_SLOWDOWN,
        lasting = perk_list(&Perk::LASTING),
        instant = perk_list(&Perk::FILLERS),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn rules_name_every_perk_and_module() {
        let rules = super::rules();
        for word in [
            "COOLANT",
            "HEAVY ROUNDS",
            "SURGE",
            "STORM",
            "CROSSFIRE",
            "overheated",
        ] {
            assert!(rules.contains(word), "{word}");
        }
        // Keep the system prompt small enough for fast local models.
        assert!(rules.split_whitespace().count() < 420);
    }
}
