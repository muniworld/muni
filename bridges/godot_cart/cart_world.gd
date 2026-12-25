extends Node
## The world of examples/cart.muni, simulated by Godot.
##
## One Godot unit is one metre, like the MuJoCo model in bridges/mujoco_cart.py.
## The cart rides a rail: the motor pulls it towards a target position with a force
## limit, the person walks as they like, and the gap is measured between their
## surfaces. The bridge in bridges/godot_cart.py sends one command per line of JSON
## over TCP; this scene answers with the measured values, then waits for the next.

const HZ := 60
const CART_HALF := 0.3  # half of the cart, in metres, along the rail
const PERSON_RADIUS := 0.2
const KP := 2000.0  # the motor's position gain, in N/m
const KV := 400.0  # the motor's velocity gain, in N s/m
const DAMPING := 5.0  # the rail's friction, in N s/m
const FORCE_LIMIT := 150.0  # what the motor can push with, in N

var port := 0
var peer := StreamPeerTCP.new()
var connected := false
var buffer := PackedByteArray()

var mass := 20.0
var cart_x := 0.0
var cart_v := 0.0
var person_x := 3.0
var target := 0.0
var speed := 0.0
var steps_left := 0


func _ready() -> void:
	port = int(OS.get_cmdline_user_args()[0])
	peer.connect_to_host("127.0.0.1", port)


func _process(_delta: float) -> void:
	# The status of a TCP connection only updates when it is polled.
	peer.poll()
	if not connected:
		if peer.get_status() != StreamPeerTCP.STATUS_CONNECTED:
			return
		connected = true
	while connected and peer.get_available_bytes() > 0:
		var chunk := peer.get_data(peer.get_available_bytes())
		if chunk[0] != OK:
			connected = false
			return
		buffer.append_array(chunk[1])
		var newline := buffer.find(0x0A)
		while newline >= 0:
			var line := buffer.slice(0, newline).get_string_from_utf8()
			buffer = buffer.slice(newline + 1)
			_command(JSON.parse_string(line))
			newline = buffer.find(0x0A)


func _physics_process(delta: float) -> void:
	if steps_left <= 0:
		return
	steps_left -= 1
	# How hard the motor pushes, and what the rail takes back.
	var force := clampf(KP * (target - cart_x) - (KV + DAMPING) * cart_v, -FORCE_LIMIT, FORCE_LIMIT)
	cart_v += delta * force / mass
	cart_x += delta * cart_v
	person_x += delta * speed
	if steps_left == 0:
		_send(_measure())


func _command(message: Dictionary) -> void:
	match message.get("type", ""):
		"init":
			mass = float(message.get("mass", 20.0))
			_send({"type": "ready"})
		"step":
			target = float(message.get("target", 0.0))
			speed = float(message.get("speed", 0.0))
			steps_left = int(message.get("steps", 0))
			if steps_left <= 0:
				_send(_measure())
		"shutdown":
			_send({"type": "bye"})
			get_tree().quit()


func _measure() -> Dictionary:
	return {
		"type": "values",
		"gap": maxf(0.0, absf(person_x - cart_x) - CART_HALF - PERSON_RADIUS),
		"cart_x": cart_x,
		"person_x": person_x,
	}


func _send(message: Dictionary) -> void:
	peer.put_data((JSON.stringify(message) + "\n").to_utf8_buffer())