# The universe view: one star system in 3D. Planets are globes wrapped in their live surface; each runs its
# own simulation. Create planets, act on them as a god, and open any planet's surface to follow its life.
# ponytail: one star system, all planets simulated every tick; background (cheap) simulation comes with Scale B.
extends Node3D

const Surface := preload("res://main.gd")
const SurfaceScene := preload("res://main.tscn")
const ORBIT_UNIT := 24.0          # scene units per orbit-distance unit
const TEX_K := 6                  # globe texture pixels per cell
const NAMES := ["Terra", "Aster", "Brine", "Cinder", "Dusk", "Ember", "Fen", "Gale", "Hollow", "Isle", "Jade", "Kelp"]

var planets: Array = []           # [{name, sim, dist, size, moon, pivot, globe, mat, moon_node, angle}]
var selected := -1
var playing := false
var ticks_per_frame := 2
var tex_turn := 0
var surface: Control = null       # open surface view, if any
var surface_planet := -1

var cam: Camera3D
var yaw := 0.6
var pitch := -0.55
var dist := 80.0
var target := Vector3.ZERO
var dragging := false
var dragged := 0.0

var ui: Control
var play_btn: Button
var clock_lbl: Label
var list_box: VBoxContainer
var info: RichTextLabel
var god_box: VBoxContainer
var creator: PanelContainer
var c_name: LineEdit
var c_dist: HSlider
var c_size: OptionButton
var c_water: HSlider
var c_tilt: HSlider
var c_moon: OptionButton
var c_preview: Label

# ---------- setup ----------

func _ready() -> void:
	get_window().content_scale_factor = DisplayServer.screen_get_scale()
	_build_space()
	_build_ui()
	_add_planet("Terra", 7, 1.0, 1, 0.45, 23.0, 1.0)  # the reference world, same as before
	_select(0)

func _build_space() -> void:
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color("#04060a")
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(0.25, 0.27, 0.32)
	env.ambient_light_energy = 0.6
	env.glow_enabled = true
	env.glow_intensity = 0.9
	env.glow_bloom = 0.2
	var we := WorldEnvironment.new(); we.environment = env; add_child(we)

	var star := MeshInstance3D.new()
	var sm := SphereMesh.new(); sm.radius = 4.0; sm.height = 8.0; star.mesh = sm
	var smat := StandardMaterial3D.new()
	smat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	smat.albedo_color = Color(1.0, 0.85, 0.55)
	smat.emission_enabled = true; smat.emission = Color(1.0, 0.75, 0.4); smat.emission_energy_multiplier = 3.0
	star.material_override = smat
	add_child(star)
	var light := OmniLight3D.new(); light.omni_range = 400.0; light.omni_attenuation = 0.2; light.light_energy = 2.2
	light.light_color = Color(1.0, 0.95, 0.85)
	add_child(light)

	# Background stars: a fixed sprinkle of tiny unshaded points.
	var mm := MultiMesh.new(); mm.transform_format = MultiMesh.TRANSFORM_3D
	var dot := SphereMesh.new(); dot.radius = 0.35; dot.height = 0.7; dot.radial_segments = 4; dot.rings = 2
	mm.mesh = dot; mm.instance_count = 900
	var rng := RandomNumberGenerator.new(); rng.seed = 42
	for i in mm.instance_count:
		var v := Vector3(rng.randfn(), rng.randfn(), rng.randfn()).normalized() * rng.randf_range(450, 600)
		mm.set_instance_transform(i, Transform3D(Basis().scaled(Vector3.ONE * rng.randf_range(0.4, 1.4)), v))
	var mmi := MultiMeshInstance3D.new(); mmi.multimesh = mm
	var dmat := StandardMaterial3D.new(); dmat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	dmat.albedo_color = Color(0.85, 0.88, 1.0)
	mmi.material_override = dmat
	add_child(mmi)

	cam = Camera3D.new(); cam.far = 2000.0; add_child(cam)
	_place_camera()

# Orbit distance d (1 = the reference planet): light falls as 1/d²; temperature offset is a softened
# equilibrium-temperature curve. [Provisional] display-side physics; the core just takes the numbers.
func _light(d: float) -> float: return 4.0 / (d * d)
func _warmth(d: float) -> float: return 150.0 * (1.0 / sqrt(d) - 1.0)

func _add_planet(pname: String, seed: int, d: float, size: int, water: float, tilt: float, moon: float) -> void:
	var dims: Vector2i = [Vector2i(64, 32), Vector2i(96, 48), Vector2i(128, 64)][size]
	# Kepler: a year lasts d^1.5 Terra years, and the planet's seasons use that same year.
	var sim := Sim.create_planet(seed, dims.x, dims.y, _light(d), _warmth(d), tilt, moon, water, int(round(400.0 * pow(d, 1.5))))
	var pivot := Node3D.new(); add_child(pivot)
	var globe := MeshInstance3D.new()
	var r: float = [2.4, 3.2, 4.0][size]
	var gm := SphereMesh.new(); gm.radius = r; gm.height = 2 * r; gm.radial_segments = 64; gm.rings = 32
	globe.mesh = gm
	var mat := StandardMaterial3D.new(); mat.roughness = 0.9
	mat.texture_filter = BaseMaterial3D.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS_ANISOTROPIC
	globe.material_override = mat
	globe.position = Vector3(d * ORBIT_UNIT, 0, 0)
	pivot.add_child(globe)
	var label := Label3D.new(); label.text = pname; label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	label.position = globe.position + Vector3(0, r + 1.2, 0); label.pixel_size = 0.012; label.font_size = 64
	label.modulate = Color(0.85, 0.9, 1.0); label.no_depth_test = true
	pivot.add_child(label)
	var moon_node: MeshInstance3D = null
	if moon > 0.0:
		moon_node = MeshInstance3D.new()
		var mmesh := SphereMesh.new(); mmesh.radius = 0.35 * sqrt(moon); mmesh.height = mmesh.radius * 2
		moon_node.mesh = mmesh
		var mmat := StandardMaterial3D.new(); mmat.albedo_color = Color(0.7, 0.7, 0.72); moon_node.material_override = mmat
		pivot.add_child(moon_node)
	var ring := MeshInstance3D.new()
	var tor := TorusMesh.new(); tor.inner_radius = d * ORBIT_UNIT - 0.06; tor.outer_radius = d * ORBIT_UNIT + 0.06
	tor.rings = 128; tor.ring_segments = 4; ring.mesh = tor
	var rmat := StandardMaterial3D.new(); rmat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	rmat.albedo_color = Color(0.4, 0.5, 0.7, 0.5); rmat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	ring.material_override = rmat
	add_child(ring)
	var p := {"name": pname, "sim": sim, "dist": d, "size": size, "moon": moon, "water": water, "tilt": tilt,
		"pivot": pivot, "globe": globe, "mat": mat, "moon_node": moon_node, "label": label,
		"phase": randf() * TAU, "radius": r, "tex_tick": -1}
	planets.append(p)
	_update_texture(p)
	_rebuild_list()

func _update_texture(p: Dictionary) -> void:
	var sim: Sim = p["sim"]
	if p["tex_tick"] == sim.tick(): return  # nothing changed (paused)
	p["tex_tick"] = sim.tick()
	var img := Image.create_from_data(sim.width() * TEX_K, sim.height() * TEX_K, false, Image.FORMAT_RGB8, sim.terrain_rgb(TEX_K, true))
	img.generate_mipmaps()
	if p.has("tex"):
		p["tex"].update(img)
	else:
		p["tex"] = ImageTexture.create_from_image(img)
		p["mat"].albedo_texture = p["tex"]

# ---------- UI ----------

func _build_ui() -> void:
	var layer := CanvasLayer.new(); add_child(layer)
	ui = Control.new(); ui.set_anchors_preset(Control.PRESET_FULL_RECT); ui.mouse_filter = Control.MOUSE_FILTER_IGNORE
	ui.theme = Surface.make_theme()
	layer.add_child(ui)

	var bar := PanelContainer.new(); bar.set_anchors_preset(Control.PRESET_TOP_WIDE)
	var hb := HBoxContainer.new(); bar.add_child(hb)
	play_btn = _button("▶ Play", toggle); play_btn.custom_minimum_size.x = 100; hb.add_child(play_btn)
	var speed := OptionButton.new()
	for t in [1, 2, 5, 10]: speed.add_item("%d ticks / frame" % t, t)
	speed.select(1); speed.item_selected.connect(func(i): ticks_per_frame = speed.get_item_id(i))
	hb.add_child(speed)
	hb.add_child(_button("+ New planet", _open_creator))
	clock_lbl = Label.new(); hb.add_child(clock_lbl)
	var sp := Control.new(); sp.size_flags_horizontal = Control.SIZE_EXPAND_FILL; hb.add_child(sp)
	var help := Label.new(); help.modulate = Color(0.6, 0.65, 0.7)
	help.text = "drag: rotate · wheel/pinch: zoom · click a planet: select · space: play/pause"
	hb.add_child(help)
	ui.add_child(bar)

	var left := PanelContainer.new(); left.position = Vector2(12, 64); left.custom_minimum_size = Vector2(230, 0)
	var lv := VBoxContainer.new(); left.add_child(lv)
	var lt := Label.new(); lt.text = "Planets"; lt.modulate = Color(0.6, 0.65, 0.7); lv.add_child(lt)
	list_box = VBoxContainer.new(); lv.add_child(list_box)
	lv.add_child(_button("☀ Star", func(): _select(-1)))
	ui.add_child(left)

	var right := PanelContainer.new()
	right.set_anchors_preset(Control.PRESET_TOP_RIGHT)
	right.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	right.custom_minimum_size.x = 380
	right.offset_top = 64; right.offset_right = -12
	var rv := VBoxContainer.new(); right.add_child(rv)
	info = RichTextLabel.new(); info.bbcode_enabled = true; info.fit_content = true; info.scroll_active = false
	rv.add_child(info)
	god_box = VBoxContainer.new(); rv.add_child(god_box)
	var gl := Label.new(); gl.text = "God controls (recorded in history)"; gl.modulate = Color(0.6, 0.65, 0.7)
	god_box.add_child(gl)
	var row1 := HBoxContainer.new(); god_box.add_child(row1)
	row1.add_child(_button("Heat +5°", func(): _god("heat", 5.0)))
	row1.add_child(_button("Cool −5°", func(): _god("heat", -5.0)))
	var row2 := HBoxContainer.new(); god_box.add_child(row2)
	row2.add_child(_button("Raise sea", func(): _god("sea", 0.05)))
	row2.add_child(_button("Lower sea", func(): _god("sea", -0.05)))
	var open := _button("Open surface →", _open_surface); open.custom_minimum_size.y = 44
	god_box.add_child(open)
	ui.add_child(right)

	_build_creator()

func _button(t: String, f: Callable) -> Button:
	var b := Button.new(); b.text = t; b.pressed.connect(f); return b

func _rebuild_list() -> void:
	for c in list_box.get_children(): c.queue_free()
	for i in planets.size():
		var idx := i
		var b := _button(planets[i]["name"], func(): _select(idx))
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		list_box.add_child(b)

func _build_creator() -> void:
	creator = PanelContainer.new(); creator.set_anchors_preset(Control.PRESET_CENTER)
	creator.grow_horizontal = Control.GROW_DIRECTION_BOTH; creator.grow_vertical = Control.GROW_DIRECTION_BOTH
	creator.custom_minimum_size = Vector2(480, 0); creator.hide()
	var v := VBoxContainer.new(); creator.add_child(v)
	var t := Label.new(); t.text = "Create a planet"; t.add_theme_font_size_override("font_size", 20); v.add_child(t)
	c_name = LineEdit.new(); v.add_child(_row("Name", c_name))
	c_dist = _slider(0.75, 1.5, 0.05, 1.0); v.add_child(_row("Orbit distance", c_dist))
	c_size = OptionButton.new()
	for s in ["Small (64×32)", "Medium (96×48)", "Large (128×64)"]: c_size.add_item(s)
	v.add_child(_row("Size", c_size))
	c_water = _slider(0.25, 0.65, 0.05, 0.45); v.add_child(_row("Sea level", c_water))
	c_tilt = _slider(0.0, 45.0, 1.0, 23.0); v.add_child(_row("Axial tilt (seasons)", c_tilt))
	c_moon = OptionButton.new()
	for s in ["No moon (no tides)", "Small moon", "Moon like Terra's", "Large moon (big tides)"]: c_moon.add_item(s)
	c_moon.select(2)
	v.add_child(_row("Moon", c_moon))
	c_preview = Label.new(); c_preview.modulate = Color(0.75, 0.8, 0.85); c_preview.autowrap_mode = TextServer.AUTOWRAP_WORD
	v.add_child(c_preview)
	for s in [c_dist, c_water, c_tilt]: s.value_changed.connect(func(_v): _preview())
	var hb := HBoxContainer.new(); v.add_child(hb)
	hb.add_child(_button("Create and seed life", _create))
	hb.add_child(_button("Cancel", func(): creator.hide()))
	ui.add_child(creator)

func _row(label: String, ctl: Control) -> Control:
	var h := HBoxContainer.new()
	var l := Label.new(); l.text = label; l.custom_minimum_size.x = 170; h.add_child(l)
	ctl.size_flags_horizontal = Control.SIZE_EXPAND_FILL; h.add_child(ctl)
	return h

func _slider(lo: float, hi: float, step: float, v: float) -> HSlider:
	var s := HSlider.new(); s.min_value = lo; s.max_value = hi; s.step = step; s.value = v
	s.custom_minimum_size.y = 28
	return s

func _preview() -> void:
	var d := c_dist.value
	c_preview.text = "Distance %.2f → sunlight %.0f%% of Terra's, about %+.0f° warmer. Sea level %.2f, tilt %.0f°." % [
		d, 100.0 * _light(d) / 4.0, _warmth(d), c_water.value, c_tilt.value]

func _open_creator() -> void:
	c_name.text = NAMES[planets.size() % NAMES.size()] if planets.size() < NAMES.size() else "World %d" % (planets.size() + 1)
	c_size.select(0)
	_preview()
	creator.show()

func _create() -> void:
	var moon: float = [0.0, 0.5, 1.0, 2.0][c_moon.selected]
	var seed := randi() % 1000000 + 1
	var pname := c_name.text.strip_edges()
	if pname == "": pname = "World %d" % (planets.size() + 1)
	_add_planet(pname, seed, c_dist.value, c_size.selected, c_water.value, c_tilt.value, moon)
	creator.hide()
	_select(planets.size() - 1)

# ---------- selection, info, god actions ----------

func _select(i: int) -> void:
	selected = i
	god_box.visible = i >= 0
	_info()

func _info() -> void:
	if selected < 0:
		var total := 0
		for p in planets: total += p["sim"].creature_count()
		info.text = "[font_size=22][b]The star[/b][/font_size]\n\n%d planets · %d creatures in total\n\n[color=#8a94a0]Pick a planet to see it and act on it, or create one with + New planet.[/color]" % [planets.size(), total]
		return
	var p: Dictionary = planets[selected]
	var sim: Sim = p["sim"]
	var moon := "none" if p["moon"] <= 0.0 else "mass %.1f× Terra's" % p["moon"]
	info.text = "[font_size=22][b]%s[/b][/font_size]\n\n" % p["name"] \
		+ "[b]%d[/b] creatures in [b]%d[/b] lineages\ntick %d\n\n" % [sim.creature_count(), sim.lineage_count(), sim.tick()] \
		+ "orbit distance %.2f · sunlight %.0f%%\nmean temperature %.1f° (offset %+.1f°)\nsea level %.2f · tilt %.0f° · moon: %s\nsurface %d×%d cells" % [
			p["dist"], 100.0 * _light(p["dist"]) / 4.0, sim.mean_temperature(), sim.temp_offset(), sim.sea_level(), p["tilt"], moon, sim.width(), sim.height()]

func _god(what: String, amount: float) -> void:
	if selected < 0: return
	var sim: Sim = planets[selected]["sim"]
	if what == "heat": sim.heat(amount)
	else: sim.set_sea(sim.sea_level() + amount)
	_info()

# ---------- time ----------

func toggle() -> void:
	playing = not playing
	play_btn.text = "❚❚ Pause" if playing else "▶ Play"

func advance(n: int) -> void:  # one clock for every planet
	for t in n:
		for i in planets.size():
			planets[i]["sim"].advance(1)
			if surface and i == surface_planet: surface.on_tick()
	if surface: surface._refresh(false)

func _process(delta: float) -> void:
	if playing: advance(ticks_per_frame)
	if surface: return
	for p in planets:  # everything moves by simulation time, so pausing stops it
		var sim: Sim = p["sim"]
		var t := float(sim.tick())
		p["pivot"].rotation.y = p["phase"] + TAU * t / sim.year_ticks()   # one orbit per simulated year
		# Two tides per day: the planet turns once every two tide cycles under its moon.
		var spin := TAU * t / (2.0 * sim.tide_ticks())
		p["globe"].basis = Basis(Vector3(0, 0, 1), deg_to_rad(p["tilt"])) * Basis(Vector3.UP, spin)
		if p["moon_node"]:
			var a := TAU * t / (sim.year_ticks() / 4.0)
			p["moon_node"].position = p["globe"].position + Vector3(cos(a), 0.15, sin(a)) * (p["radius"] + 2.6)
	if planets.size() > 0:  # refresh one globe per frame
		tex_turn = (tex_turn + 1) % planets.size()
		_update_texture(planets[tex_turn])
	if Engine.get_process_frames() % 15 == 0: _info()
	if planets.size() > 0: clock_lbl.text = "   tick %d" % planets[0]["sim"].tick()
	if selected >= 0:
		target = target.lerp(planets[selected]["globe"].global_position, min(1.0, delta * 4.0))
	else:
		target = target.lerp(Vector3.ZERO, min(1.0, delta * 4.0))
	_place_camera()

# ---------- camera and picking ----------

func _place_camera() -> void:
	var d := dist if selected < 0 else dist * 0.3
	var off := Vector3(cos(pitch) * sin(yaw), -sin(pitch), cos(pitch) * cos(yaw)) * d
	cam.position = target + off
	cam.look_at(target, Vector3.UP)

func _unhandled_input(e: InputEvent) -> void:
	if surface: return
	if e is InputEventKey and e.pressed and not e.echo and e.keycode == KEY_SPACE:
		toggle(); return
	if e is InputEventMagnifyGesture:
		dist = clamp(dist / e.factor, 30.0, 260.0); return
	if e is InputEventPanGesture:
		yaw -= e.delta.x * 0.03; pitch = clamp(pitch - e.delta.y * 0.03, -1.45, 1.45); return
	if e is InputEventMouseMotion and dragging:
		yaw -= e.relative.x * 0.006; pitch = clamp(pitch - e.relative.y * 0.006, -1.45, 1.45)
		dragged += e.relative.length(); return
	if e is InputEventMouseButton:
		if e.button_index == MOUSE_BUTTON_WHEEL_UP and e.pressed: dist = clamp(dist / 1.1, 30.0, 260.0)
		elif e.button_index == MOUSE_BUTTON_WHEEL_DOWN and e.pressed: dist = clamp(dist * 1.1, 30.0, 260.0)
		elif e.button_index == MOUSE_BUTTON_LEFT:
			if e.pressed:
				dragging = true; dragged = 0.0
			else:
				dragging = false
				if dragged < 5.0: _pick(e.position)

func _pick(at: Vector2) -> void:
	var best := -2
	var bd := 48.0
	for i in planets.size():
		var pos: Vector3 = planets[i]["globe"].global_position
		if cam.is_position_behind(pos): continue
		var d := cam.unproject_position(pos).distance_to(at)
		if d < bd: bd = d; best = i
	if cam.unproject_position(Vector3.ZERO).distance_to(at) < bd: best = -1
	if best != -2: _select(best)

# ---------- surface ----------

func _open_surface() -> void:
	if selected < 0: return
	var p: Dictionary = planets[selected]
	surface = SurfaceScene.instantiate()
	surface.sim = p["sim"]
	surface.clock = self
	surface.planet_name = p["name"]
	surface.on_back = _close_surface
	surface_planet = selected
	ui.visible = false
	var layer := CanvasLayer.new(); layer.layer = 2; layer.name = "SurfaceLayer"; add_child(layer)
	layer.add_child(surface)

func _close_surface() -> void:
	var layer := surface.get_parent()
	surface = null
	surface_planet = -1
	layer.queue_free()
	ui.visible = true
