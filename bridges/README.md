# Bridges

Programs that are the world of a Muni agent. They speak the [world protocol](../spec/world-protocol.md).

| File | Contents |
| :--- | :--- |
| [`muni_world.py`](muni_world.py) | A helper of a few lines for Python. Copy it next to your own simulator |
| [`room.py`](room.py) | A room with thick walls and people in it, for [`examples/room.muni`](../examples/room.muni) |
| [`mujoco_cart.py`](mujoco_cart.py) | A cart with weight and a limited motor in the [MuJoCo](https://mujoco.org) physics engine, for [`examples/cart.muni`](../examples/cart.muni) |
| [`godot_cart.py`](godot_cart.py) | The same cart as a [Godot](https://godotengine.org) scene that computes its own motion, run headless, for [`examples/cart.muni`](../examples/cart.muni) |

From the root of this repository:

```bash
muni run examples/room.muni --simulator "python3 bridges/room.py"
```

```bash
pip install mujoco
```

```bash
muni run examples/cart.muni --simulator "python3 bridges/mujoco_cart.py"
```

The Godot bridge needs [Godot 4](https://godotengine.org/download) on the PATH, or `--godot` pointed at it.
Godot cannot read the world protocol from its own stdin, so `godot_cart.py` is a thin interpreter between
`muni` and the scene in [`godot_cart/`](godot_cart/), which you can also open in the Godot editor.

```bash
muni run examples/cart.muni --simulator "python3 bridges/godot_cart.py"
```

Each can break the assumptions of their program on purpose: `--outside -25` for the room, `--load 400` for the carts. The runtime notices, reports it and runs the fallback.
