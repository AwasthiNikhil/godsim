# Live follow view (Phase C). Runs the Rust core in-process; the map fills the window, a tabbed side panel
# holds the creature's story, lineages and deaths.
# ponytail: one script builds the whole UI in code; split into scenes when it stops fitting in one head.
extends Control

const SEED := 7
var W := 96   # set from the planet in _ready
var H := 48
const HAB_COLOURS := [Color("#123a6b"), Color("#2f6fa8"), Color("#b8a46a"), Color("#3f6b35"), Color("#7c7468")]
const HAB_NAMES := ["deep water", "shallow water", "tidal flat", "lowland", "highland"]
const TERRAIN_KEY := [["0b2347", "deep sea"], ["2f7fb8", "shallow sea (coast moves with the tide)"],
	["a8996e", "sand the tide uncovers"], ["2e6a2b", "green: plenty of plant food"], ["b79f6c", "dry: little food left"],
	["dcc289", "desert (hot)"], ["8c907c", "tundra (cold)"], ["f1f5f8", "snow and sea ice"], ["7a7068", "rock (high ground)"]]
# The 12 largest living lineages get these; a colour stays with its lineage while it stays in the top 12.
const PALETTE := ["#e6194b", "#3cb44b", "#ffe119", "#4363d8", "#f58231", "#911eb4", "#42d4f4", "#f032e6", "#bfef45", "#fabed4", "#dcbeff", "#ffffff"]
const OTHER := Color("#6b7280")
const HUNTER := Color("#ff4a3a")
const FAMILY := Color("#7df9ff")
const BG := Color("#14181e")
const PANEL := Color("#1c222b")
const MUTED := Color("#8a94a0")
const SAMPLE_EVERY := 10  # ticks between lineage-chart samples

var sim: Sim                      # set before adding to the tree to view a given planet
var clock: Object = null          # the universe, when embedded: it owns time for all planets
var on_back := Callable()         # back to the universe
var planet_name := ""
var playing := false
var ticks_per_frame := 2
var cs := PackedFloat32Array()    # living creatures, 6 floats each: name, x, y, lineage, size, diet
var index_of := {}                # name -> offset into cs
var colour_of := {}               # lineage -> Color
var history: Array = []           # [{tick, counts: {lineage: n}}]
var hab_tex: ImageTexture
var terrain_tick := -1
var show_habitats := false
var use_3d := true
var view3d: SubViewportContainer
var s3d: Node3D
var text_timer := 0.0

var selected := -1
var following := false
var family := PackedInt32Array()
var hovered := -1
var lineage_hl := -1              # highlighted lineage, -1 none
var chart_hover := ""
var why_lineage := -1             # extinct lineage whose "Why?" is shown

var zoom := 1.0
var offset := Vector2.ZERO
var dragging := false
var dragged := 0.0

var map: Control
var tip: PanelContainer
var tip_lbl: Label
var legend_box: PanelContainer
var legend: RichTextLabel
var play_btn: Button
var status: Label
var tabs: TabContainer
var life: RichTextLabel
var follow_btn: Button
var carry_pick: OptionButton
var carry_row: HBoxContainer
var carry_note: Label
var chart: Control
var lineage_info: RichTextLabel
var feed: RichTextLabel
var cause_pick: OptionButton
var only_hl: CheckBox

# ---------- setup ----------

func _ready() -> void:
	if sim == null: sim = Sim.create(SEED, W, H, true)
	W = sim.width(); H = sim.height()
	get_window().content_scale_factor = DisplayServer.screen_get_scale()  # Retina: readable text
	theme = make_theme()
	set_anchors_preset(PRESET_FULL_RECT)
	var bg := ColorRect.new(); bg.color = BG; bg.set_anchors_preset(PRESET_FULL_RECT); add_child(bg)

	var root := VBoxContainer.new(); root.set_anchors_preset(PRESET_FULL_RECT); add_child(root)
	root.add_theme_constant_override("separation", 0)
	root.add_child(_top_bar())
	var split := HSplitContainer.new(); split.size_flags_vertical = SIZE_EXPAND_FILL; root.add_child(split)
	split.add_child(_map_area())
	split.add_child(_side_panel())

	_build_habitat()
	s3d.setup(self)
	_show_mode()
	_refresh(true)
	map.resized.connect(_fit)

static func make_theme() -> Theme:
	var t := Theme.new()
	t.default_font_size = 16
	var sb := StyleBoxFlat.new(); sb.bg_color = PANEL; sb.set_content_margin_all(10); sb.set_corner_radius_all(6)
	t.set_stylebox("panel", "PanelContainer", sb)
	t.set_stylebox("panel", "TabContainer", sb)
	t.set_color("font_color", "Label", Color("#d8dde3"))
	t.set_color("default_color", "RichTextLabel", Color("#d8dde3"))
	t.set_font_size("normal_font_size", "RichTextLabel", 15)
	t.set_font_size("bold_font_size", "RichTextLabel", 15)
	t.set_constant("separation", "HBoxContainer", 8)
	t.set_constant("separation", "VBoxContainer", 8)
	return t

func _top_bar() -> Control:
	var p := PanelContainer.new()
	var sb := StyleBoxFlat.new(); sb.bg_color = PANEL; sb.content_margin_left = 12; sb.content_margin_right = 12
	sb.content_margin_top = 6; sb.content_margin_bottom = 6
	p.add_theme_stylebox_override("panel", sb)
	var bar := HBoxContainer.new(); p.add_child(bar)
	if on_back.is_valid(): bar.add_child(_button("← Universe", on_back))
	play_btn = _button("▶ Play", _toggle); play_btn.custom_minimum_size.x = 100; bar.add_child(play_btn)
	bar.add_child(_button("Step", func(): _advance(1)))
	var speed := OptionButton.new()
	for t in [1, 2, 5, 10, 20]: speed.add_item("%d ticks / frame" % t, t)
	speed.select(1)
	speed.item_selected.connect(func(i):
		ticks_per_frame = speed.get_item_id(i)
		if clock: clock.ticks_per_frame = ticks_per_frame)
	if clock:
		ticks_per_frame = clock.ticks_per_frame
		for j in speed.item_count:
			if speed.get_item_id(j) == ticks_per_frame: speed.select(j)
	bar.add_child(speed)
	status = Label.new(); bar.add_child(status)
	var spacer := Control.new(); spacer.size_flags_horizontal = SIZE_EXPAND_FILL; bar.add_child(spacer)
	var help := Label.new(); help.modulate = MUTED
	help.text = "drag: turn (3D) or pan · shift/right-drag, two fingers: pan · wheel/pinch: zoom"
	help.clip_text = true; help.size_flags_horizontal = SIZE_EXPAND_FILL; help.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	bar.add_child(help)
	if clock == null:  # ponytail: universe save/load comes later; one-planet save/load only standalone
		bar.add_child(_button("Save", _save))
		bar.add_child(_button("Load", _load))
	var hab_check := CheckBox.new(); hab_check.text = "Habitats"
	hab_check.tooltip_text = "Show the simulation's habitat classes instead of the detailed terrain"
	hab_check.toggled.connect(func(on): show_habitats = on; _build_habitat(); map.queue_redraw(); _recolour())
	bar.add_child(hab_check)
	var v3 := CheckBox.new(); v3.text = "3D"; v3.button_pressed = use_3d
	v3.tooltip_text = "3D terrain and bodies, or the flat map"
	v3.toggled.connect(func(on): use_3d = on; _show_mode(); _refresh(true))
	bar.add_child(v3)
	bar.add_child(_button("Fit map", _fit_view))
	return p

func _map_area() -> Control:
	var area := Control.new()
	area.size_flags_horizontal = SIZE_EXPAND_FILL
	area.size_flags_stretch_ratio = 2.6
	map = Control.new(); map.set_anchors_preset(PRESET_FULL_RECT)
	map.clip_contents = true
	map.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	map.draw.connect(_draw_map)
	map.gui_input.connect(_map_input)
	map.mouse_exited.connect(func(): hovered = -1; tip.hide())
	area.add_child(map)

	view3d = SubViewportContainer.new(); view3d.set_anchors_preset(PRESET_FULL_RECT); view3d.stretch = true
	var vp := SubViewport.new(); vp.own_world_3d = true; vp.msaa_3d = Viewport.MSAA_4X
	vp.handle_input_locally = false
	view3d.add_child(vp)
	s3d = Node3D.new(); s3d.set_script(preload("res://surface3d.gd")); vp.add_child(s3d)
	view3d.gui_input.connect(_map_input)
	view3d.mouse_exited.connect(func(): hovered = -1; tip.hide())
	area.add_child(view3d)

	legend_box = PanelContainer.new()
	legend_box.set_anchors_preset(PRESET_BOTTOM_LEFT)
	legend_box.grow_vertical = GROW_DIRECTION_BEGIN
	legend_box.position = Vector2(10, -10)
	var lv := VBoxContainer.new(); legend_box.add_child(lv)
	var toggle := _button("Legend ▾", func(): legend.visible = not legend.visible)
	toggle.flat = true; toggle.alignment = HORIZONTAL_ALIGNMENT_LEFT; lv.add_child(toggle)
	legend = RichTextLabel.new(); legend.bbcode_enabled = true; legend.fit_content = true
	legend.custom_minimum_size.x = 300; legend.scroll_active = false
	lv.add_child(legend)
	area.add_child(legend_box)
	area.resized.connect(func(): legend_box.position = Vector2(10, area.size.y - legend_box.size.y - 10))
	legend_box.resized.connect(func(): legend_box.position = Vector2(10, area.size.y - legend_box.size.y - 10))

	tip = PanelContainer.new(); tip.mouse_filter = MOUSE_FILTER_IGNORE; tip.hide()
	tip_lbl = Label.new(); tip.add_child(tip_lbl)
	area.add_child(tip)
	return area

func _side_panel() -> Control:
	tabs = TabContainer.new()
	tabs.custom_minimum_size.x = 500
	tabs.size_flags_horizontal = SIZE_EXPAND_FILL

	var c := VBoxContainer.new(); c.name = "Creature"; tabs.add_child(c)
	var row := HBoxContainer.new(); c.add_child(row)
	follow_btn = _button("Follow", _toggle_follow); follow_btn.toggle_mode = true; row.add_child(follow_btn)
	row.add_child(_button("Show on map", func(): _centre_on(selected)))
	carry_row = HBoxContainer.new(); c.add_child(carry_row)  # god power: seed this lineage elsewhere
	carry_row.add_child(_button("Carry 30 of its lineage to", _carry))
	carry_pick = OptionButton.new(); carry_pick.size_flags_horizontal = SIZE_EXPAND_FILL; carry_row.add_child(carry_pick)
	carry_row.visible = false
	carry_note = Label.new(); carry_note.modulate = Color(0.55, 0.9, 0.7); carry_note.autowrap_mode = TextServer.AUTOWRAP_WORD
	c.add_child(carry_note)
	life = _rich(); c.add_child(life)
	life.text = "[color=#8a94a0]Click a creature on the map, or any #number, to read its story.\n\nFollow keeps the camera on it; when it dies the camera moves to its oldest living descendant, so you can follow a family line.[/color]"

	var l := VBoxContainer.new(); l.name = "Lineages"; tabs.add_child(l)
	var hint := Label.new(); hint.modulate = MUTED; hint.autowrap_mode = TextServer.AUTOWRAP_WORD
	hint.text = "Living count of the 12 largest lineages over time. Hover to read, click to highlight on the map."
	l.add_child(hint)
	chart = Control.new(); chart.custom_minimum_size.y = 300
	chart.draw.connect(_draw_chart); chart.gui_input.connect(_chart_input)
	chart.mouse_exited.connect(func(): chart_hover = ""; chart.queue_redraw())
	l.add_child(chart)
	lineage_info = _rich(); l.add_child(lineage_info)

	var d := VBoxContainer.new(); d.name = "Deaths"; tabs.add_child(d)
	var frow := HBoxContainer.new(); d.add_child(frow)
	cause_pick = OptionButton.new()
	for item in ["All causes", "Starved", "Exposure", "Eaten", "Old age"]: cause_pick.add_item(item)
	cause_pick.item_selected.connect(func(_i): _refresh_text())
	frow.add_child(cause_pick)
	only_hl = CheckBox.new(); only_hl.text = "Only the highlighted lineage"
	only_hl.toggled.connect(func(_b): _refresh_text())
	frow.add_child(only_hl)
	feed = _rich(); d.add_child(feed)
	return tabs

func _button(t: String, f: Callable) -> Button:
	var b := Button.new(); b.text = t; b.pressed.connect(f); return b

func _rich() -> RichTextLabel:
	var r := RichTextLabel.new()
	r.bbcode_enabled = true
	r.size_flags_vertical = SIZE_EXPAND_FILL
	r.selection_enabled = true
	r.meta_clicked.connect(_on_link)
	return r

func _build_habitat() -> void:  # detailed terrain from the live fields (tide, plants, temperature)
	var img: Image
	if show_habitats:  # the classes the simulation uses, one flat colour per cell
		img = Image.create(W, H, false, Image.FORMAT_RGB8)
		var hab := sim.habitat()
		for y in H:
			for x in W:
				img.set_pixel(x, H - 1 - y, HAB_COLOURS[hab[y * W + x]])
		img.resize(W * 12, H * 12, Image.INTERPOLATE_NEAREST)
	else:
		img = Image.create_from_data(W * 12, H * 12, false, Image.FORMAT_RGB8, sim.terrain_rgb(12, false))
	if hab_tex: hab_tex.update(img)
	else: hab_tex = ImageTexture.create_from_image(img)
	terrain_tick = sim.tick()

# ---------- time ----------

func _unhandled_input(e: InputEvent) -> void:
	if e is InputEventKey and e.pressed and not e.echo and e.keycode == KEY_SPACE:
		_toggle(); get_viewport().set_input_as_handled()

func _toggle() -> void:
	if clock:
		clock.toggle(); playing = clock.playing
	else:
		playing = not playing
	play_btn.text = "❚❚ Pause" if playing else "▶ Play"

func _process(delta: float) -> void:
	text_timer += delta
	if clock:
		if playing != clock.playing: playing = clock.playing; play_btn.text = "❚❚ Pause" if playing else "▶ Play"
	elif playing:
		_advance(ticks_per_frame)

func on_tick() -> void:  # the universe calls this after each tick of this planet
	if sim.tick() % SAMPLE_EVERY == 0: _sample()

func _advance(n: int) -> void:
	if clock:
		clock.advance(n); return
	for i in n:
		sim.advance(1)
		if sim.tick() % SAMPLE_EVERY == 0: _sample()
	_refresh(false)

func _save_path() -> String:
	return OS.get_user_data_dir() + "/world.godsim"

func _save() -> void:
	status.text = "   saved tick %d" % sim.tick() if sim.save_to(_save_path()) else "   save failed"

func _load() -> void:  # the world resumes exactly; the view's records (stories, feed, chart) restart here
	var loaded := Sim.load_from(_save_path())
	if loaded == null:
		status.text = "   no save to load"; return
	sim = loaded
	history.clear(); selected = -1; family = PackedInt32Array(); lineage_hl = -1; _stop_follow()
	life.text = ""
	_refresh(true)
	status.text += "   (loaded)"

func _sample() -> void:
	var counts := {}
	var c := sim.creatures()
	for i in range(0, c.size(), 6):
		var r := int(c[i + 3]); counts[r] = counts.get(r, 0) + 1
	history.append({"tick": sim.tick(), "counts": counts})
	if history.size() > 600:  # ponytail: halve resolution when long; keep a real series in S2
		var kept: Array = []
		for i in range(0, history.size(), 2): kept.append(history[i])
		history = kept

func _refresh(force: bool) -> void:
	cs = sim.creatures()
	index_of.clear()
	for i in range(0, cs.size(), 6): index_of[int(cs[i])] = i
	status.text = "   %s   tick %d   ·   %d creatures" % [planet_name, sim.tick(), cs.size() / 6]
	if force or colour_of.is_empty() or sim.tick() % 50 == 0: _recolour()
	if following and selected >= 0:
		var n := sim.living_descendant(selected)
		if n < 0:
			following = false; follow_btn.button_pressed = false
		elif n != selected:
			_select(n)
		_centre_on(selected)
	if force or sim.tick() - terrain_tick >= 10: _build_habitat()  # tide and plants move; ~10 ticks is enough
	if use_3d: s3d.refresh()
	else: map.queue_redraw()
	if force or not playing or text_timer > 0.3:  # text is the slow part
		text_timer = 0.0
		_refresh_text()

func _refresh_text() -> void:
	var cause := cause_pick.selected - 1
	var lin := lineage_hl if only_hl.button_pressed else -1
	feed.text = "\n".join(sim.feed(cause, lin, 150))
	if selected >= 0: life.text = _life_text(selected)
	_lineage_text()
	chart.queue_redraw()

# ---------- colours and legend ----------

func _recolour() -> void:
	var counts := {}
	for i in range(0, cs.size(), 6):
		var r := int(cs[i + 3]); counts[r] = counts.get(r, 0) + 1
	var roots := counts.keys()
	roots.sort_custom(func(a, b): return counts[a] > counts[b])
	var top := roots.slice(0, 12)
	for r in colour_of.keys():
		if r not in top: colour_of.erase(r)
	var used := colour_of.values()
	for r in top:
		if r in colour_of: continue
		for p in PALETTE:
			var c := Color(p)
			if c not in used:
				colour_of[r] = c; used.append(c); break
	var t := ""
	if show_habitats:
		for i in HAB_NAMES.size():
			t += "[color=#%s][font_size=22]■[/font_size][/color] %s\n" % [HAB_COLOURS[i].to_html(false), HAB_NAMES[i]]
	else:
		for kv in TERRAIN_KEY:
			t += "[color=#%s][font_size=22]■[/font_size][/color] %s\n" % [kv[0], kv[1]]
	t += "[color=#%s][font_size=22]○[/font_size][/color] red ring: hunter (diet ≥ 0.3)\n" % HUNTER.to_html(false)
	t += "[color=#%s][font_size=22]○[/font_size][/color] cyan ring: parent / children of the selected\n" % FAMILY.to_html(false)
	t += "[color=#%s][font_size=22]●[/font_size][/color] grey: smaller lineages · lineage colours: Lineages tab" % OTHER.to_html(false)
	legend.text = t

func _lcol(r: int) -> Color:
	return colour_of.get(r, OTHER)

# ---------- map ----------

func _scale() -> float:  # map pixels per cell
	return min(map.size.x / W, map.size.y / H) * zoom

func _fit_view() -> void:  # the Fit button
	if use_3d:
		s3d.goal = Vector3(W / 2.0, 0, H / 2.0); s3d.dist = 70.0; s3d.pitch = -0.75; _stop_follow()
	else:
		_fit()

func _fit() -> void:
	zoom = 1.0
	offset = (map.size - Vector2(W, H) * _scale()) / 2
	map.queue_redraw()

func _zoom_at(at: Vector2, factor: float) -> void:
	var z: float = clamp(zoom * factor, 1.0, 24.0)
	offset = at - (at - offset) * (z / zoom)
	zoom = z
	map.queue_redraw()

func _screen(i: int) -> Vector2:
	return offset + Vector2(cs[i + 1], H - cs[i + 2]) * _scale()

func _centre_on(n: int) -> void:
	if use_3d: s3d.focus(n); return
	if n not in index_of: return
	if zoom < 4.0: zoom = 4.0
	offset = map.size / 2 - Vector2(cs[index_of[n] + 1], H - cs[index_of[n] + 2]) * _scale()
	map.queue_redraw()

func _draw_map() -> void:
	var s := _scale()
	map.draw_texture_rect(hab_tex, Rect2(offset, Vector2(W, H) * s), false)
	var fam := {}
	for f in family: fam[f] = true
	for i in range(0, cs.size(), 6):
		var p := _screen(i)
		if p.x < -20 or p.y < -20 or p.x > map.size.x + 20 or p.y > map.size.y + 20: continue
		var r: float = clamp(sqrt(cs[i + 4]) * s * 0.12, 1.5, 6.5)
		var lin := int(cs[i + 3])
		var c := _lcol(lin)
		if lineage_hl >= 0 and lin != lineage_hl: c = Color(c, 0.18)
		map.draw_circle(p, r + 0.8, Color(0, 0, 0, c.a * 0.8))
		map.draw_circle(p, r, c)
		if cs[i + 5] >= 0.3 and c.a > 0.5: map.draw_arc(p, r + 1.0, 0, TAU, 12, HUNTER, 1.5)
		var n := int(cs[i])
		if fam.has(n): map.draw_arc(p, r + 3.5, 0, TAU, 16, FAMILY, 2.0)
		if n == selected: map.draw_arc(p, r + 6.0, 0, TAU, 24, Color.WHITE, 2.5)
		if n == hovered: map.draw_arc(p, r + 3.0, 0, TAU, 16, Color(1, 1, 1, 0.6), 1.5)

func _nearest(at: Vector2) -> int:
	if use_3d: return s3d.nearest(at)
	var best := -1
	var bd := 14.0  # pixels
	for i in range(0, cs.size(), 6):
		var d := _screen(i).distance_to(at)
		if d < bd: bd = d; best = int(cs[i])
	return best

func _show_mode() -> void:
	map.visible = not use_3d
	view3d.visible = use_3d

func _map_input(e: InputEvent) -> void:
	if use_3d and s3d.camera_input(e): return
	if e is InputEventMagnifyGesture:
		_zoom_at(e.position, e.factor); return
	if e is InputEventPanGesture:
		offset -= e.delta * 12.0; _stop_follow(); map.queue_redraw(); return
	if e is InputEventMouseMotion:
		if dragging:
			offset += e.relative; dragged += e.relative.length(); _stop_follow(); map.queue_redraw()
		else:
			_hover(e.position)
		return
	if not e is InputEventMouseButton: return
	if e.pressed and e.button_index == MOUSE_BUTTON_WHEEL_UP: _zoom_at(e.position, 1.15); return
	if e.pressed and e.button_index == MOUSE_BUTTON_WHEEL_DOWN: _zoom_at(e.position, 1 / 1.15); return
	if e.button_index != MOUSE_BUTTON_LEFT: return
	if e.pressed:
		dragging = true; dragged = 0.0; return
	dragging = false
	if dragged > 4.0: return  # a pan, not a click
	var n := _nearest(e.position)
	if n >= 0: _select(n)

func _hover(at: Vector2) -> void:
	var n := _nearest(at)
	if n != hovered:
		hovered = n
		map.queue_redraw()
	if n < 0:
		tip.hide(); return
	var i: int = index_of[n]
	var diet: float = cs[i + 5]
	tip_lbl.text = "#%d · lineage %d\nsize %.1f · diet %.2f%s" % [n, int(cs[i + 3]), cs[i + 4], diet, " · hunter" if diet >= 0.3 else ""]
	tip.reset_size()
	tip.position = (at + Vector2(16, 16)).min(map.size - tip.size)
	tip.show()

# ---------- creature ----------

func _on_link(m) -> void:
	var s := str(m)
	if s.begins_with("L"):
		_highlight(int(s.substr(1)))
	elif s.begins_with("X"):
		why_lineage = int(s.substr(1)); tabs.current_tab = 1; _lineage_text()
	else:
		_select(int(s))
		tabs.current_tab = 0

func _carry() -> void:
	if selected < 0 or carry_pick.selected < 0: return
	carry_note.text = clock.carry(sim, sim.lineage_of(selected), carry_pick.get_item_id(carry_pick.selected), 30)

func _select(n: int) -> void:
	selected = n
	carry_note.text = ""
	if clock:
		var keep := carry_pick.get_item_id(carry_pick.selected) if carry_pick.selected >= 0 else -1
		carry_pick.clear()
		for w in clock.world_names(sim): carry_pick.add_item(w[1], w[0])
		carry_row.visible = carry_pick.item_count > 0
		var k := carry_pick.get_item_index(keep) if keep >= 0 else -1
		if k >= 0: carry_pick.select(k)
	family = sim.family(n)
	life.text = _life_text(n)
	map.queue_redraw()

func _life_text(n: int) -> String:
	var lin := sim.lineage_of(n)
	var head := "[font_size=20][b]#%d[/b][/font_size]   [color=#%s]●[/color] [url=L%d]lineage %d[/url]" % [n, _lcol(lin).to_html(false), lin, lin]
	var state := "" if n in index_of else "   [color=#8a94a0](not alive)[/color]"
	var body := sim.life(n).split("\n", true, 1)
	var t := head + state + "\n\n" + (body[1] if body.size() > 1 else "")
	var why := sim.why_creature(n)
	if why != "": t += "\n\n[font_size=18]Why?[/font_size]\n" + why
	return t

func _toggle_follow() -> void:
	following = follow_btn.button_pressed and selected >= 0
	follow_btn.button_pressed = following
	if following: _centre_on(selected)

func _stop_follow() -> void:
	if following:
		following = false; follow_btn.button_pressed = false

# ---------- lineages ----------

func _highlight(r: int) -> void:
	lineage_hl = -1 if lineage_hl == r else r
	map.queue_redraw()
	if use_3d: s3d.refresh()
	_refresh_text()

func _lineage_text() -> void:
	var t := ""
	if chart_hover != "": t += chart_hover + "\n\n"
	if why_lineage >= 0:
		t += sim.why_lineage(why_lineage) + "   [url=X-1](close)[/url]\n\n"
	if lineage_hl < 0:
		t += "[color=#8a94a0]No lineage highlighted.[/color]\n\n"
	else:
		var members: Array = []
		for i in range(0, cs.size(), 6):
			if int(cs[i + 3]) == lineage_hl: members.append(int(cs[i]))
		t += "[color=#%s]●[/color] [b]lineage %d[/b]: %d living   [url=L%d](clear)[/url]\n" % [_lcol(lineage_hl).to_html(false), lineage_hl, members.size(), lineage_hl]
		for m in members.slice(0, 40): t += "[url=%d]#%d[/url] " % [m, m]
		if members.size() > 40: t += "…"
		t += "\n\n"
	var keys := colour_of.keys()
	var now := {}
	for i in range(0, cs.size(), 6):
		var r := int(cs[i + 3]); now[r] = now.get(r, 0) + 1
	keys.sort_custom(func(a, b): return now.get(a, 0) > now.get(b, 0))
	for r in keys:
		t += "[color=#%s]●[/color] [url=L%d]%d[/url]  %d living\n" % [colour_of[r].to_html(false), r, r, now.get(r, 0)]
	var ex := sim.extinctions()
	if ex.size() > 0:
		t += "\n[b]Died out[/b] (%d) — click for why:\n" % (ex.size() / 2)
		for i in range(0, min(ex.size(), 60), 2):
			t += "[url=X%d]%d[/url] [color=#8a94a0]t%d[/color]   " % [ex[i + 1], ex[i + 1], ex[i]]
	lineage_info.text = t

func _chart_layout() -> Dictionary:
	var maxpop := 1
	for h in history:
		var tot := 0
		for r in colour_of: tot += h["counts"].get(r, 0)
		maxpop = max(maxpop, tot)
	return {"max": maxpop, "dx": chart.size.x / max(1, history.size() - 1)}

func _draw_chart() -> void:
	chart.draw_rect(Rect2(Vector2.ZERO, chart.size), BG)
	if history.size() < 2: return
	var lay := _chart_layout()
	var hgt := chart.size.y
	var bottoms := PackedFloat32Array(); bottoms.resize(history.size()); bottoms.fill(hgt)
	for r in colour_of.keys():
		var top := PackedVector2Array(); var bot := PackedVector2Array()
		for i in history.size():
			var v: float = history[i]["counts"].get(r, 0) * hgt / lay["max"]
			bot.append(Vector2(i * lay["dx"], bottoms[i]))
			bottoms[i] -= v
			top.append(Vector2(i * lay["dx"], bottoms[i]))
		bot.reverse()
		var c: Color = colour_of[r]
		if lineage_hl >= 0 and r != lineage_hl: c = Color(c, 0.25)
		chart.draw_colored_polygon(top + bot, c)
	var font := get_theme_default_font()
	chart.draw_string(font, Vector2(6, 18), "%d" % lay["max"], HORIZONTAL_ALIGNMENT_LEFT, -1, 13, MUTED)
	chart.draw_string(font, Vector2(chart.size.x - 90, hgt - 6), "tick %d" % history[-1]["tick"], HORIZONTAL_ALIGNMENT_LEFT, -1, 13, MUTED)

func _chart_hit(at: Vector2) -> int:  # lineage under the pointer, or -1
	if history.size() < 2: return -1
	var lay := _chart_layout()
	var i: int = clamp(int(round(at.x / lay["dx"])), 0, history.size() - 1)
	var y := chart.size.y
	for r in colour_of.keys():
		var v: float = history[i]["counts"].get(r, 0) * chart.size.y / lay["max"]
		if at.y <= y and at.y >= y - v: return r
		y -= v
	return -1

func _chart_input(e: InputEvent) -> void:
	if e is InputEventMouseMotion:
		var r := _chart_hit(e.position)
		if r < 0:
			chart_hover = ""
		else:
			var lay := _chart_layout()
			var i: int = clamp(int(round(e.position.x / lay["dx"])), 0, history.size() - 1)
			chart_hover = "[color=#%s]●[/color] lineage %d: %d living at tick %d" % [_lcol(r).to_html(false), r, history[i]["counts"].get(r, 0), history[i]["tick"]]
		_lineage_text()
	elif e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
		var r := _chart_hit(e.position)
		if r >= 0: _highlight(r)
