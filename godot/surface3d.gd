# 3D surface: the planet's terrain in relief with a sea that moves with the tide, and every creature
# as a small 3D body built from its own body parts. Lives in a SubViewport inside the surface view;
# the host (main.gd) owns selection, panels and time.
extends Node3D

var host                          # main.gd
var cam: Camera3D
var yaw := 0.6
var pitch := -0.75
var dist := 70.0
var target := Vector3.ZERO
var goal := Vector3.ZERO          # where the camera target is easing to
var mms: Array[MultiMesh] = []
var positions := PackedVector3Array()
var sea: MeshInstance3D
var marker: MeshInstance3D
var terrain_mat: StandardMaterial3D
var hs := 7.0

func setup(h) -> void:
	host = h
	var sim: Sim = host.sim
	hs = sim.height_scale()
	var W: int = host.W
	var H: int = host.H

	var env := Environment.new()
	var sky := Sky.new(); var sm := ProceduralSkyMaterial.new()
	sm.sky_top_color = Color(0.32, 0.5, 0.78); sm.sky_horizon_color = Color(0.7, 0.78, 0.86)
	sm.ground_bottom_color = Color(0.1, 0.12, 0.14); sm.ground_horizon_color = Color(0.5, 0.55, 0.6)
	sky.sky_material = sm; env.sky = sky; env.background_mode = Environment.BG_SKY
	env.ambient_light_source = Environment.AMBIENT_SOURCE_SKY; env.ambient_light_energy = 0.35
	env.tonemap_mode = Environment.TONE_MAPPER_ACES; env.tonemap_exposure = 0.9
	env.fog_enabled = true; env.fog_light_color = Color(0.68, 0.76, 0.85); env.fog_density = 0.0015
	var we := WorldEnvironment.new(); we.environment = env; add_child(we)
	var sun := DirectionalLight3D.new(); sun.rotation_degrees = Vector3(-50, -35, 0)
	sun.light_energy = 1.0; sun.shadow_enabled = true; sun.directional_shadow_max_distance = 150.0
	add_child(sun)

	# Terrain: one vertex per cell centre, plus a wrapped column so the east edge meets the west.
	var hts := sim.heights()
	var st := SurfaceTool.new(); st.begin(Mesh.PRIMITIVE_TRIANGLES)
	for j in H:
		for i in W + 1:
			st.set_uv(Vector2((i + 0.5) / W, (H - (j + 0.5)) / H))
			st.add_vertex(Vector3(i + 0.5, hts[j * W + (i % W)] * hs, H - (j + 0.5)))
	for j in H - 1:
		for i in W:
			var a := j * (W + 1) + i
			var b := a + 1
			var c := a + (W + 1)
			var d := c + 1
			st.add_index(a); st.add_index(c); st.add_index(b)
			st.add_index(b); st.add_index(c); st.add_index(d)
	st.generate_normals()
	var terrain := MeshInstance3D.new(); terrain.mesh = st.commit()
	terrain_mat = StandardMaterial3D.new(); terrain_mat.roughness = 0.95
	terrain_mat.texture_repeat = true
	terrain.material_override = terrain_mat
	add_child(terrain)

	sea = MeshInstance3D.new()
	var pm := PlaneMesh.new(); pm.size = Vector2(W + 1, H); sea.mesh = pm
	var smat := StandardMaterial3D.new(); smat.albedo_color = Color(0.12, 0.38, 0.62, 0.5)
	smat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA; smat.roughness = 0.08; smat.metallic = 0.2
	sea.material_override = smat; sea.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(sea)

	# Body part meshes, in the order the core sends them: body, limb, fin, mouth, eye, shell.
	var body := SphereMesh.new(); body.radius = 0.5; body.height = 1.0; body.radial_segments = 12; body.rings = 6
	var limb := CylinderMesh.new(); limb.top_radius = 0.5; limb.bottom_radius = 0.35; limb.height = 1.0; limb.radial_segments = 6; limb.rings = 1
	var fin := BoxMesh.new()
	var mouth := CylinderMesh.new(); mouth.top_radius = 0.0; mouth.bottom_radius = 0.5; mouth.height = 1.0; mouth.radial_segments = 8; mouth.rings = 1
	var eye := SphereMesh.new(); eye.radius = 1.0; eye.height = 2.0; eye.radial_segments = 8; eye.rings = 4
	var shell := SphereMesh.new(); shell.radius = 0.5; shell.height = 1.0; shell.radial_segments = 12; shell.rings = 6; shell.is_hemisphere = true
	var mat := StandardMaterial3D.new(); mat.vertex_color_use_as_albedo = true; mat.roughness = 0.6
	for m in [body, limb, fin, mouth, eye, shell]:
		var mm := MultiMesh.new(); mm.transform_format = MultiMesh.TRANSFORM_3D; mm.use_colors = true; mm.mesh = m
		var mmi := MultiMeshInstance3D.new(); mmi.multimesh = mm; mmi.material_override = mat
		add_child(mmi); mms.append(mm)

	marker = MeshInstance3D.new()
	var tor := TorusMesh.new(); tor.inner_radius = 0.9; tor.outer_radius = 1.05; marker.mesh = tor
	var mk := StandardMaterial3D.new(); mk.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED; mk.albedo_color = Color.WHITE
	mk.no_depth_test = true
	marker.material_override = mk; marker.hide(); add_child(marker)

	cam = Camera3D.new(); cam.far = 600.0; cam.fov = 50.0; add_child(cam)
	goal = Vector3(W / 2.0, 0, H / 2.0); target = goal
	_place()

func refresh() -> void:  # after the world advanced, or when colours / selection change
	var sim: Sim = host.sim
	terrain_mat.albedo_texture = host.hab_tex
	sea.position = Vector3(host.W / 2.0 + 0.5, sim.sea_now() * hs, host.H / 2.0)
	var cols := PackedColorArray()
	var cs: PackedFloat32Array = host.cs
	cols.resize(cs.size() / 6)
	for i in range(0, cs.size(), 6):
		var lin := int(cs[i + 3])
		var c: Color = host._lcol(lin)
		if host.lineage_hl >= 0 and lin != host.lineage_hl: c = Color(0.35, 0.35, 0.37)
		cols[i / 6] = c
	var out: Array = sim.bodies3d(cols)
	for k in 6:
		var buf: PackedFloat32Array = out[k]
		mms[k].instance_count = buf.size() / 16
		if buf.size() > 0: mms[k].buffer = buf
	positions = out[6]

func pos_of(n: int) -> Variant:
	if n not in host.index_of: return null
	return positions[host.index_of[n] / 6]

func focus(n: int) -> void:
	var p = pos_of(n)
	if p == null: return
	goal = p
	if dist > 18.0: dist = 18.0

func _process(delta: float) -> void:
	if host == null: return
	if host.following and host.selected >= 0:
		var p = pos_of(host.selected)
		if p != null: goal = p
	target = target.lerp(goal, min(1.0, delta * 5.0))
	var sp = pos_of(host.selected) if host.selected >= 0 else null
	marker.visible = sp != null
	if sp != null:
		marker.position = sp + Vector3(0, 0.05, 0)
		marker.scale = Vector3.ONE * clamp(dist * 0.02, 0.5, 3.0)
	_place()

func _place() -> void:
	cam.position = target + Vector3(cos(pitch) * sin(yaw), -sin(pitch), cos(pitch) * cos(yaw)) * dist
	cam.look_at(target, Vector3.UP)

func nearest(at: Vector2) -> int:
	var best := -1
	var bd := 22.0
	var cs: PackedFloat32Array = host.cs
	for i in positions.size():
		var p := positions[i]
		if cam.is_position_behind(p): continue
		var d := cam.unproject_position(p).distance_to(at)
		if d < bd: bd = d; best = int(cs[i * 6])
	return best

# Camera input; returns true when it used the event. Clicks and hover stay with the host.
func camera_input(e: InputEvent) -> bool:
	if e is InputEventMagnifyGesture:
		dist = clamp(dist / e.factor, 3.0, 160.0); return true
	if e is InputEventPanGesture:  # two-finger scroll: move over the ground
		_pan(e.delta * 0.6); return true
	if e is InputEventMouseButton and e.pressed:
		if e.button_index == MOUSE_BUTTON_WHEEL_UP: dist = clamp(dist / 1.12, 3.0, 160.0); return true
		if e.button_index == MOUSE_BUTTON_WHEEL_DOWN: dist = clamp(dist * 1.12, 3.0, 160.0); return true
	if e is InputEventMouseMotion and host.dragging:
		if e.button_mask & MOUSE_BUTTON_MASK_RIGHT or Input.is_key_pressed(KEY_SHIFT):
			_pan(-e.relative * 0.08)
		else:
			yaw -= e.relative.x * 0.007; pitch = clamp(pitch - e.relative.y * 0.007, -1.5, -0.08)
		host.dragged += e.relative.length()
		return true
	return false

func _pan(d: Vector2) -> void:
	var fw := Vector3(-sin(yaw), 0, -cos(yaw))
	var right := Vector3(cos(yaw), 0, -sin(yaw))
	goal += (right * d.x - fw * d.y) * dist * 0.03
	target = goal
	host._stop_follow()
