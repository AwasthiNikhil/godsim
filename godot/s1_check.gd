# S1 port check: the core inside Godot must give the same hash as `sim-cli determinism --ticks 20000 --width 64 --height 32`.
# Run: godot --headless --path godot --script s1_check.gd
extends SceneTree

const EXPECTED := "76392766799ba133"

func _init() -> void:
	var sim := Sim.create(1, 64, 32, false)
	sim.advance(20000)
	var h := sim.hash_hex()
	print("ticks %d  creatures %d  hash %s  expected %s  -> %s" % [sim.tick(), sim.creature_count(), h, EXPECTED, "PASS" if h == EXPECTED else "FAIL"])
	quit(0 if h == EXPECTED else 1)
