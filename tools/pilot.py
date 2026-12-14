"""Receding-horizon controller in playfield coordinates. No game-side assists."""
from math import cos, sin, pi, hypot


def clearance(dx, dy, vx, vy, duration):
    """Minimum distance between two moving centres over a time interval."""
    t = min(duration, max(0, -(dx*vx + dy*vy) / max(1e-9, vx*vx + vy*vy)))
    return hypot(dx + vx*t, dy + vy*t)


def reward_target(s, x, y, move):
    """Meet a drifting item near the defensive line, without chasing it offscreen."""
    options = []
    for item in s.get("pickups", []):
        kind = item["kind"]
        if kind in ("ExtraLife", "REPAIR") and s["lives"] >= 5:
            continue
        if kind in ("Graze", "SURGE") and s["graze"] >= 95:
            continue
        a, b = item["xy"]
        drift = item["drift"]
        # Begin lining up early enough to cross the vertical distance.
        eta = (a-x)/max(0.1, -drift)
        if a < -15 or a < x-2 or eta > 0.85 + abs(b-y)/9:
            continue
        value = {"ExtraLife": 5, "REPAIR": 5, "Weapon": 4, "ARSENAL": 4,
                 "PLATING": 4, "MAGNET": 3, "Graze": 1, "SURGE": 1}.get(kind, 2)
        dx = a + drift*move - x
        # Let the item approach instead of flying deep into the enemy wave.
        intercept = min(dx, max(0, -9-x))
        options.append((value-0.18*abs(b-y)-abs(eta)*0.4, intercept, b-y, item["reach"]))
    return max(options) if options else None


def choose(s, previous=None):
    if not s["ship"]:
        return {"ms": 150}, False
    x, y = s["ship"]["xy"]
    radius = s["ship"]["radius"] or 0.15
    old = {e["id"]: e["xy"] for e in previous["enemies"]} if previous else {}
    dt = max(0.01, s["time_s"] - previous["time_s"]) if previous else 1
    enemies = []
    for e in s["enemies"]:
        if not e["in_plane"]:
            continue
        a, b = e["xy"]
        px, py = old.get(e["id"], (a+4*dt, b))
        enemies.append((a-x, b-y, (a-px)/dt, (b-py)/dt, (e["radius"] or 0.6)+radius))
    bullets = [(b["xy"][0]-x, b["xy"][1]-y, *b["v"], (b["radius"] or 0.15)+radius)
               for b in s["bullets"]]
    horizon = 0.6
    stay = min((clearance(a,b,u,v,horizon)-r for a,b,u,v,r in bullets), default=99)
    ms = 150 if stay < 1.4 or any(hypot(a,b) < 4 for a,b,*_ in enemies) else 275
    move = ms/1000
    terrain = s["terrain"]
    targets = [(a, b+v*min(0.7, a/max(15, 40-u))) for a,b,u,v,_ in enemies if a > 0]
    aim = min(targets, key=lambda p: p[0]+abs(p[1])*1.5)[1] if targets else -y*0.25

    reward = reward_target(s, x, y, move)

    def evaluate(velocity):
        vx, vy = velocity
        # Fly one command, then allow for a stationary ship until replanning.
        def gap(obj):
            a,b,u,v,r = obj
            return min(clearance(a,b,u-vx,v-vy,move),
                       clearance(a+(u-vx)*move,b+(v-vy)*move,u,v,horizon-move))-r

        shot = min(map(gap, bullets), default=99)
        enemy = min(map(gap, enemies), default=99)
        hull = 99
        for i in range(1, 13):
            t = i*horizon/12
            dx, dy = vx*min(move,t), vy*min(move,t)
            sample = x+dx+s["scroll_speed"]*t
            index = round((sample-terrain[0][0])*2)
            _, floor, roof = terrain[max(0,min(len(terrain)-1,index))]
            altitude = y+dy
            hull = min(hull, altitude-floor-0.5,
                       (roof if roof is not None else 9)-altitude-0.5,
                       15.5-abs(x+dx), 8.5-abs(altitude))
        # Safety dominates aim. Prefer room to turn and the left third of the screen.
        risk = (1000*max(0, 0.6-shot)**2 + 500*max(0, 0.85-hull)**2
                + 100*max(0, 0.5-enemy)**2 + 5*max(0, 1.25-shot)**2)
        cost = risk + abs(aim-vy*move) + 0.6*abs(x+vx*move+10) + 0.04*hypot(vx,vy)
        if reward and min(shot-0.6, hull-0.85, enemy-0.5) >= 0:
            _, rx, ry, reach = reward
            distance = hypot(rx-vx*move, ry-vy*move)
            cost -= 3 * max(0, hypot(rx, ry)+3.5-max(0, distance-0.25*reach))
        return cost, shot, hull, enemy

    choices = [(0,0), (0,max(-11,min(11,aim/move)))]
    if reward:
        _, rx, ry, _ = reward
        scale = max(move, hypot(rx, ry)/11)
        choices.append((rx/scale, ry/scale))
    choices.extend((speed*cos(i*pi/8), speed*sin(i*pi/8))
                   for speed in (5,11) for i in range(16))
    velocity = min(choices, key=lambda v: evaluate(v)[0])
    _, shot, hull, enemy = evaluate(velocity)
    dodge = stay <= 0 and shot > 0.25 and s["ship"]["immune_s"] <= 0
    fire = bool(targets) and not s["overheated"] and s["heat"] < 0.82 and min(shot,hull,enemy) > 0
    return dict(ms=ms, x=velocity[0]/11, y=velocity[1]/11, fire=fire,
                parry=stay < 0.1 and s["graze"] >= 50), dodge
