# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp==1.30.0"]
# ///
"""Visible smoke test against the actual MCP server and game."""
import argparse
import asyncio
import json
import sys
from pathlib import Path

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from pilot import choose


async def survive(call, s, seconds):
    previous = None
    dodges = 0
    while s["state"] == "Playing" and s["time_s"] < seconds:
        command, dodge = choose(s, previous)
        previous, s = s, await call("step", **command)
        if s["collected"]:
            print("Collected", s["collected"], "at", round(s["time_s"], 2),
                  "loadout", previous["loadout"], "->", s["loadout"],
                  "graze", previous["graze"], "->", s["graze"],
                  "lives", previous["lives"], "->", s["lives"],
                  "perk", s["perk"], "overdrive", s["overdrive_s"], flush=True)
        if dodge and s["lives"] == previous["lives"] and s["ship"]:
            dodges += 1
            print("Avoided projected collision", command, flush=True)
    print("Survival run", s["time_s"], s["score"], s["lives"], "evasive steps", dodges, flush=True)
    await asyncio.sleep(2)


async def main(args):
    server = Path(__file__).with_name("spaceshooter_mcp.py")
    params = StdioServerParameters(command=sys.executable, args=[str(server)])
    async with stdio_client(params) as streams, ClientSession(*streams) as client:
        await client.initialize()
        print([t.name for t in (await client.list_tools()).tools])

        async def call(tool, **args):
            response = await client.call_tool("spaceshooter_" + tool, args)
            assert not response.isError, response.content
            s = response.structuredContent or json.loads(response.content[0].text)
            print(s["state"], s["level"], round(s["time_s"], 2),
                  (s["ship"] or {}).get("xy"), "shots", s["player_shots"],
                  "score", s["score"], "lives", s["lives"],
                  "threats", s["enemy_count"], s["bullet_count"],
                  "items", [item["kind"] for item in s["pickups"]], flush=True)
            return s

        assert (await call("status"))["state"] == "Menu"
        start = await call("game", action="start")
        if not args.restart_test:
            await survive(call, start, args.seconds)
            return

        # A separate smoke test deliberately reaches Game Over to verify continue.
        await asyncio.sleep(1)
        up = await call("step", ms=400, x=0.6, y=0.8, fire=True)
        assert up["ship"]["xy"][1] > start["ship"]["xy"][1] and up["player_shots"]
        await asyncio.sleep(0.6)
        assert (await call("status"))["time_s"] == up["time_s"]
        s = await call("step", ms=700, y=-1, fire=True)
        assert s["ship"]["xy"][1] < up["ship"]["xy"][1]
        for x, y, ms in [(-1, 0, 350), (0, 1, 380), (0, 0, 2500),
                         (0, 1, 320), (0, -1, 320), (0, 0, 2500)]:
            await asyncio.sleep(0.35)
            s = await call("step", ms=ms, x=x, y=y, fire=True)
        for _ in range(25):
            if s["state"] != "Playing":
                break
            ship = s["ship"]
            targets = [e["xy"] for e in s["enemies"] if ship and e["xy"][0] > ship["xy"][0]]
            dy = targets[0][1] - ship["xy"][1] if targets else 0
            if abs(dy) > 0.4:
                s = await call("step", ms=min(650, round(abs(dy)*90)), y=1 if dy > 0 else -1, fire=True)
            else:
                s = await call("step", ms=950, fire=s["heat"] < 0.8)
        while s["state"] == "Playing" and s["time_s"] < 90:
            s = await call("step", ms=2500, y=-1)
        assert s["state"] == "GameOver" and s["score"] > 0
        await asyncio.sleep(2)
        s = await call("game", action="continue")
        assert s["state"] == "Playing" and s["score"] == 0 and s["lives"] == start["lives"]
        await call("step", ms=1500, fire=True)
        await asyncio.sleep(2)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--restart-test", action="store_true")
    parser.add_argument("--seconds", type=float, default=60)
    asyncio.run(main(parser.parse_args()))
