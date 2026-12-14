# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp==1.30.0"]
# ///
"""Local stdio MCP server. Owns only the child it launches."""
import json
import os
import socket
import subprocess
import sys
import tempfile
import threading
from contextlib import ExitStack
from pathlib import Path
from typing import Annotated, Literal

from mcp.server.fastmcp import FastMCP
from pydantic import Field

ROOT = Path(__file__).resolve().parents[1]
server = FastMCP("spaceshooter")
lock = threading.Lock()
resources = ExitStack()
link = None


def stop(child):
    try:
        child.wait(timeout=2)
    except subprocess.TimeoutExpired:
        child.terminate()
        child.wait(timeout=5)


def launch():
    # Keep the Unix socket path below macOS's 104-byte limit.
    folder = resources.enter_context(tempfile.TemporaryDirectory(dir="/tmp"))
    path = str(Path(folder) / "game.sock")
    with socket.socket(socket.AF_UNIX) as listener:
        listener.bind(path)
        listener.listen(1)
        listener.settimeout(0.5)
        env = dict(os.environ, SPACESHOOTER_MCP_SOCKET=path, BEVY_ASSET_ROOT=str(ROOT))
        env.pop("SPACESHOOTER_CAPTURE", None)
        child = subprocess.Popen(
            ["cargo", "run", "--locked", "--release", "--features", "mcp"],
            cwd=ROOT, env=env, stdin=subprocess.DEVNULL, stdout=sys.stderr,
        )
        resources.callback(stop, child)
        for _ in range(120):
            try:
                conn, _ = listener.accept()
                break
            except TimeoutError:
                if child.poll() is not None:
                    raise RuntimeError("Game exited during launch. Check Cargo logs.")
        else:
            raise TimeoutError("Prebuild with cargo build --release --features mcp and retry.")
    resources.enter_context(conn)
    conn.settimeout(30)
    return resources.enter_context(conn.makefile("rwb"))


def request(op, **args):
    global link
    with lock:
        try:
            if link is None:
                link = launch()
            link.write(json.dumps(dict(op=op, **args), allow_nan=False).encode() + b"\n")
            link.flush()
            line = link.readline()
            if not line:
                raise RuntimeError("Game closed. Call status to open a new session.")
            result = json.loads(line)
        except Exception:
            link = None
            resources.close()
            raise
        if "error" in result:
            raise ValueError(result["error"])
        return result


@server.tool()
def spaceshooter_status() -> dict[str, object]:
    """Open the visible game if needed and read its state. Playing freezes between steps.
    Positions are [x,y], right/up positive, field ±16 by ±9. Bullet v is units/s.
    Nearest 32 enemies and 32 hostile bullets. Terrain samples [x,ground,ceiling].
    Pickups give kind, xy, horizontal drift, reach and optional gate (choose one).
    Collected lists actual pickups from the last step. Loadout shows equipped weapons.
    Ship is null while respawning. Heat is 0–1, graze is 0–100.
    """
    return request("status")


@server.tool()
def spaceshooter_game(action: Literal["start", "continue", "menu", "resume"]) -> dict[str, object]:
    """Start from Menu, resume from Paused, continue a GameOver checkpoint, or return
    to menu from GameOver/Victory. Wait for end_ready on end screens. Returns status.
    """
    return request(action)


@server.tool()
def spaceshooter_step(
    ms: Annotated[int, Field(ge=1, le=5000)],
    x: Annotated[float, Field(ge=-1, le=1)] = 0,
    y: Annotated[float, Field(ge=-1, le=1)] = 0,
    fire: bool = False,
    focus: bool = False,
    parry: bool = False,
) -> dict[str, object]:
    """Play for 1–5000 simulation ms, then freeze and return status. x right, y up.
    Full speed 11 units/s, focus 5. Release fire to cool. Parry taps once.
    Use neutral input to wait or respawn. Stop early on GameOver or Victory.
    """
    return request("step", ms=ms, x=x, y=y, fire=fire, focus=focus, parry=parry)


if __name__ == "__main__":
    with resources:
        server.run(transport="stdio")
