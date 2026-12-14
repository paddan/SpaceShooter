import unittest

from pilot import choose, clearance


def scene():
    return dict(ship=dict(xy=[-10, 0], radius=0.15, immune_s=0), enemies=[], bullets=[],
                time_s=1, scroll_speed=4, heat=0, overheated=False, graze=0,
                terrain=[(x/2, -9, None) for x in range(-28, 1)])


class PilotTests(unittest.TestCase):
    def test_crossing_projectile_overrides_aim(self):
        s = scene()
        s["enemies"] = [dict(id="1", xy=[5, 0], radius=0.5, in_plane=True)]
        s["bullets"] = [dict(xy=[-8, 0], v=[-10, 0], radius=0.2)]
        cmd, dodge = choose(s)
        self.assertTrue(dodge)
        self.assertGreater(abs(cmd["y"]), 0.4)
        self.assertGreater(clearance(2, 0, -10-11*cmd["x"], -11*cmd["y"], 0.15), 0.35)
        s["bullets"][0]["v"] = [10, 0]
        cmd, dodge = choose(s)
        self.assertFalse(dodge)
        self.assertAlmostEqual(cmd["y"], 0)
        self.assertTrue(cmd["fire"])

    def test_rising_floor_and_low_roof(self):
        for direction in (1, -1):
            s = scene()
            for i, (x, _, _) in enumerate(s["terrain"]):
                if x > -9:
                    s["terrain"][i] = (x, 0, None) if direction == 1 else (x, -9, 0)
            cmd, _ = choose(s)
            self.assertGreater(cmd["y"]*direction - cmd["x"], 0)

    def test_closing_enemy_and_hot_guns(self):
        s = scene()
        s["heat"] = 0.95
        s["enemies"] = [dict(id="a", xy=[-8, 0], radius=0.8, in_plane=True)]
        cmd, _ = choose(s)
        self.assertFalse(cmd["fire"])
        self.assertGreater(abs(cmd["y"])+abs(cmd["x"]), 0)

    def test_wait_for_respawn(self):
        self.assertEqual(choose({"ship": None}), ({"ms": 150}, False))

    def test_intercept_weapon_and_avoid_bullet_on_the_way(self):
        s = scene()
        s["pickups"] = [dict(kind="Weapon", xy=[-8, 2], drift=-4, reach=0.8)]
        cmd, _ = choose(s)
        self.assertGreater(cmd["y"], 0.5)
        s["bullets"] = [dict(xy=[-8, 2], v=[-10, 0], radius=0.25)]
        cmd, _ = choose(s)
        self.assertGreater(clearance(2, 2, -10-11*cmd["x"], -11*cmd["y"], 0.275), 0.4)

    def test_skip_redundant_rewards(self):
        s = scene()
        s.update(lives=5, graze=100)
        s["pickups"] = [dict(kind=k, xy=[-8, 2], drift=-4, reach=0.8)
                        for k in ("ExtraLife", "Graze")]
        cmd, _ = choose(s)
        self.assertEqual(cmd["y"], 0)
