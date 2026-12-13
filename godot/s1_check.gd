# S1 checks inside Godot (run: godot --headless --path godot --script s1_check.gd). Each world must end on the
# same hash as `sim-cli determinism --ticks 20000 --width 64 --height 32 [--bodies]`, however it is driven:
# straight through; in uneven steps with every view read in between (what pausing, speed changes and
# following do); and saved to disk halfway, reloaded, and finished.
extends SceneTree

const EXPECTED := {false: "76392766799ba133", true: "4d9b245eeaa43a14"}
const TICKS := 20000

func _init() -> void:
	var ok := true
	for bodies in [false, true]:
		var a := Sim.create(1, 64, 32, bodies)
		a.advance(TICKS)
		ok = _report("bodies %s, straight" % bodies, a, bodies) and ok

		var b := Sim.create(1, 64, 32, bodies)
		var k := 0
		while b.tick() < TICKS:
			b.advance(min(1 + (k * 7919) % 53, TICKS - b.tick()))
			var cs := b.creatures(); b.feed(-1, -1, 50); b.habitat()
			if cs.size() > 0:
				var n := int(cs[0]); b.life(n); b.family(n); b.living_descendant(n); b.lineage_of(n)
			k += 1
		ok = _report("bodies %s, uneven steps + reads" % bodies, b, bodies) and ok

		var c := Sim.create(1, 64, 32, bodies)
		c.advance(TICKS / 2)
		var path := OS.get_user_data_dir() + "/s1_check.godsim"
		c.save_to(path)
		var d := Sim.load_from(path)
		d.advance(TICKS - d.tick())
		ok = _report("bodies %s, saved at %d, reloaded" % [bodies, TICKS / 2], d, bodies) and ok
	print("S1 in Godot: ", "PASS" if ok else "FAIL")
	quit(0 if ok else 1)

func _report(what: String, sim: Sim, bodies: bool) -> bool:
	var h := sim.hash_hex()
	print("%-36s tick %d  hash %s  %s" % [what, sim.tick(), h, "ok" if h == EXPECTED[bodies] else "MISMATCH, expected " + EXPECTED[bodies]])
	return h == EXPECTED[bodies]
