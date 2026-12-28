"""examples/cart.muni with the Godot engine, run headless.

    muni run examples/cart.muni --simulator "python3 bridges/godot_cart.py"

Godot cannot read the world protocol from its own stdin, so this program is the
interpreter between the two: it speaks the world protocol here, and forwards every
action to the Godot scene in bridges/godot_cart, which moves the cart and the person
and measures the gap between them. It needs a Godot 4 on the PATH, or `--godot`.

The proof assumes that the cart gets where it wants to be, up to a small error. With
`--load 400` it is too heavy for its motor, and `muni` reports a broken assumption.
"""

import argparse
import json
import os
import random
import shutil
import socket
import subprocess
import sys
from pathlib import Path

from muni_world import serve

options = argparse.ArgumentParser()
options.add_argument("--load", type=float, default=0.0, help="what the cart carries, in kg")
options.add_argument("--seed", type=int, default=1)
options.add_argument("--godot", default="godot", help="the Godot 4 executable to run")
options = options.parse_args()

GAP = "distance(self, person)"
HERE = Path(__file__).resolve().parent
dice = random.Random(options.seed)
tension = 0.2
tick = 1.0
cart_x = 0.0


class Channel:
    """One JSON object per line over a TCP connection, like the world protocol."""

    def __init__(self, connection):
        self.connection = connection
        self.buffer = b""

    def send(self, message):
        self.connection.sendall(json.dumps(message).encode("utf-8") + b"\n")

    def receive(self):
        while b"\n" not in self.buffer:
            chunk = self.connection.recv(65536)
            if not chunk:
                raise ConnectionError("the Godot scene closed the connection")
            self.buffer += chunk
        line, self.buffer = self.buffer.split(b"\n", 1)
        return json.loads(line)


def start_godot(port):
    executable = shutil.which(options.godot)
    if not executable:
        sys.exit(f"Godot 4 was not found. Install it, or give its path with --godot. Tried: {options.godot}")
    command = [executable]
    # A .cmd or .bat needs the command interpreter, as on any Windows machine.
    if os.path.splitext(executable)[1].lower() in (".cmd", ".bat"):
        command = [os.environ.get("COMSPEC", "cmd.exe"), "/c", executable]
    process = subprocess.Popen(
        command
        + ["--headless", "--fixed-fps", "60", "--path", str(HERE / "godot_cart"), "res://cart_world.tscn", "--", str(port)],
        # Godot must never write to this process's stdout: the protocol lives there.
        stdout=subprocess.DEVNULL,
    )
    return process


def main():
    global tick, cart_x

    listener = socket.socket()
    listener.bind(("127.0.0.1", 0))
    listener.listen(1)
    listener.settimeout(30)
    process = start_godot(listener.getsockname()[1])
    try:
        connection, _ = listener.accept()
    except socket.timeout:
        process.kill()
        raise RuntimeError(
            f"Godot did not connect. Is Godot 4 installed and on the PATH? Tried: {options.godot}"
        )
    finally:
        listener.close()

    channel = Channel(connection)
    channel.send({"type": "init", "mass": 20.0 + options.load})
    if channel.receive()["type"] != "ready":
        raise RuntimeError("the Godot scene did not say it is ready")

    def values():
        global cart_x
        channel.send({"type": "step", "target": 0.0, "speed": 0.0, "steps": 0})
        message = channel.receive()
        cart_x = message["cart_x"]
        return {GAP: message["gap"]}

    def start(hello):
        global tick
        tick = hello.get("tick") or tick
        return {**values(), "person.tension": tension}

    def act(message):
        global tension, cart_x
        # More distance means driving away from the person, who stands in front.
        target = cart_x - message["expected"].get(GAP, 0.0)
        # Someone who likes the cart a little too much.
        speed = dice.uniform(-0.45, 0.25)
        channel.send(
            {
                "type": "step",
                "target": target,
                "speed": speed,
                "steps": max(1, round(tick * 60)),
            }
        )
        now = channel.receive()
        cart_x = now["cart_x"]
        gap = now["gap"]
        tension += 0.3 * (max(0.0, 1.0 - gap / 2.5) - tension)
        if dice.random() < 0.05:
            tension += 0.6  # something startled them
        tension = min(1.0, tension)
        return {GAP: gap, "person.tension": tension}

    try:
        serve("Godot", start, act)
    finally:
        try:
            channel.send({"type": "shutdown"})
        except OSError:
            pass
        process.kill()
        process.wait()


main()
