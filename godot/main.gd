# Live follow view (Phase C start). Runs the Rust core in-process and draws map, feed and one creature's story.
# ponytail: one script builds the whole UI in code; split into scenes when the view grows.
extends Control

const SEED := 7
const W := 96
const H := 48
const HAB_COLOURS := [Color("#123a6b"), Color("#2f6fa8"), Color("#b8a46a"), Color("#3f6b35"), Color("#7c7468")]
const HAB_NAMES := ["deep water", "shallow water", "tidal flat", "lowland", "highland"]
# The 12 largest living lineages get these; colours stay with a lineage while it stays in the top 12.
const PALETTE := ["#e6194b", "#3cb44b", "#ffe119", "#4363d8", "#f58231", "#911eb4", "#42d4f4", "#f032e6", "#bfef45", "#fabed4", "#dcbeff", "#ffffff"]
const OTHER := Color("#6b7280")

var sim: Sim
var playing := false
var ticks_per_frame := 2
var selected := -1
var cs := PackedFloat32Array()
var colour_of := {}   # lineage -> Color
var hab_tex: ImageTexture
var since_text := 0.0
var zoom := 1.0              # 1 = whole world fits the map panel
var offset := Vector2.ZERO   # map panel pixels
var dragging := false
var dragged := 0.0

var map: Control
var play_btn: Button
var tick_lbl: Label
var feed: RichTextLabel
var life: RichTextLabel
var legend: RichTextLabel

func _ready() -> void:
	sim = Sim.create(SEED, W, H, true)
	# Retina: scale the whole UI by the screen's scale so text is readable.
	get_window().content_scale_factor = DisplayServer.screen_get_scale()
	theme = Theme.new()
	theme.default_font_size = 16
	set_anchors_preset(PRESET_FULL_RECT)
	var split := HSplitContainer.new()
	split.set_anchors_preset(PRESET_FULL_RECT)
	add_child(split)

	var left := VBoxContainer.new()
	left.size_flags_horizontal = SIZE_EXPAND_FILL
	split.add_child(left)
	var bar := HBoxContainer.new()
	left.add_child(bar)
	play_btn = Button.new(); play_btn.text = "Play"; play_btn.pressed.connect(_toggle); bar.add_child(play_btn)
	var step := Button.new(); step.text = "Step"; step.pressed.connect(func(): _advance(1)); bar.add_child(step)
	var speed := OptionButton.new()
	for t in [1, 2, 5, 10, 20]: speed.add_item("%d ticks/frame" % t, t)
	speed.select(1)
	speed.item_selected.connect(func(i): ticks_per_frame = speed.get_item_id(i))
	bar.add_child(speed)
	var fit := Button.new(); fit.text = "Fit map"; fit.pressed.connect(_fit); bar.add_child(fit)
	tick_lbl = Label.new(); bar.add_child(tick_lbl)
	var help := Label.new(); help.text = "   wheel/pinch: zoom · drag or two-finger scroll: pan · click: select"
	help.modulate = Color(0.6, 0.65, 0.7); bar.add_child(help)

	map = Control.new()
	map.size_flags_vertical = SIZE_EXPAND_FILL
	map.clip_contents = true
	map.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST  # sharp cells when zoomed in
	map.draw.connect(_draw_map)
	map.gui_input.connect(_map_input)
	left.add_child(map)
	legend = _text(0); legend.fit_content = true; left.add_child(legend)

	var right := VBoxContainer.new()
	right.custom_minimum_size.x = 460
	split.add_child(right)
	right.add_child(_heading("Deaths (newest first, click a number)"))
	feed = _text(0); feed.size_flags_vertical = SIZE_EXPAND_FILL; right.add_child(feed)
	right.add_child(_heading("Life story (click a creature)"))
	life = _text(0); life.size_flags_vertical = SIZE_EXPAND_FILL; right.add_child(life)

	_build_habitat()
	_refresh(true)
	map.resized.connect(_fit)

func _heading(t: String) -> Label:
	var l := Label.new(); l.text = t; l.modulate = Color(0.6, 0.65, 0.7); return l

func _text(min_h: int) -> RichTextLabel:
	var r := RichTextLabel.new()
	r.bbcode_enabled = true
	r.scroll_following = false
	r.custom_minimum_size.y = min_h
	r.add_theme_font_size_override("normal_font_size", 15)
	r.add_theme_font_size_override("bold_font_size", 15)
	r.meta_clicked.connect(func(m): _select(int(str(m))))
	return r

func _build_habitat() -> void:
	var hab := sim.habitat()
	var img := Image.create(W, H, false, Image.FORMAT_RGB8)
	for y in H:
		for x in W:
			img.set_pixel(x, H - 1 - y, HAB_COLOURS[hab[y * W + x]])  # row 0 is the south pole; north up
	hab_tex = ImageTexture.create_from_image(img)

func _toggle() -> void:
	playing = not playing
	play_btn.text = "Pause" if playing else "Play"

func _process(delta: float) -> void:
	if playing:
		_advance(ticks_per_frame)
	since_text += delta

func _advance(n: int) -> void:
	sim.advance(n)
	_refresh(false)

func _refresh(force: bool) -> void:
	cs = sim.creatures()
	tick_lbl.text = "  tick %d   creatures %d" % [sim.tick(), cs.size() / 6]
	if force or sim.tick() % 50 == 0 or colour_of.is_empty():
		_recolour()
	map.queue_redraw()
	if force or not playing or since_text > 0.3:  # text panels are the slow part
		since_text = 0.0
		feed.text = "\n".join(sim.feed())
		if selected >= 0:
			life.text = sim.life(selected)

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
	var parts := []
	for i in HAB_NAMES.size():
		parts.append("[color=#%s][font_size=24]■[/font_size][/color] %s" % [HAB_COLOURS[i].to_html(false), HAB_NAMES[i]])
	var line2 := []
	for r in top:
		line2.append("[color=#%s][font_size=24]●[/font_size][/color] %d (%d)" % [colour_of[r].to_html(false), r, counts[r]])
	legend.text = "   ".join(parts) + "\n" + "   ".join(line2) + "   [color=#6b7280]●[/color] other lineages   [color=#ff4a3a]○[/color] ring = hunter (diet ≥ 0.3)   lineage (living count)"

func _scale() -> float:  # map pixels per cell
	return min(map.size.x / W, map.size.y / H) * zoom

func _fit() -> void:  # whole world, centred in the panel
	zoom = 1.0
	offset = (map.size - Vector2(W, H) * _scale()) / 2
	map.queue_redraw()

func _zoom_at(at: Vector2, factor: float) -> void:
	var z: float = clamp(zoom * factor, 1.0, 24.0)
	offset = at - (at - offset) * (z / zoom)
	zoom = z
	map.queue_redraw()

func _draw_map() -> void:
	var s := _scale()
	map.draw_texture_rect(hab_tex, Rect2(offset, Vector2(W, H) * s), false)
	for i in range(0, cs.size(), 6):
		var p := offset + Vector2(cs[i + 1], H - cs[i + 2]) * s
		if p.x < -20 or p.y < -20 or p.x > map.size.x + 20 or p.y > map.size.y + 20: continue
		var r: float = clamp(sqrt(cs[i + 4]) * s * 0.2, 1.5, 12.0)
		map.draw_circle(p, r + 0.8, Color(0, 0, 0, 0.8))  # dark edge so dots read on any habitat
		map.draw_circle(p, r, colour_of.get(int(cs[i + 3]), OTHER))
		if cs[i + 5] >= 0.3:
			map.draw_arc(p, r + 1.0, 0, TAU, 12, Color("#ff4a3a"), 1.5)
		if int(cs[i]) == selected:
			map.draw_arc(p, r + 5.0, 0, TAU, 20, Color.WHITE, 2.0)

func _map_input(e: InputEvent) -> void:
	if e is InputEventMagnifyGesture:
		_zoom_at(e.position, e.factor); return
	if e is InputEventPanGesture:
		offset -= e.delta * 12.0; map.queue_redraw(); return
	if e is InputEventMouseMotion and dragging:
		offset += e.relative; dragged += e.relative.length(); map.queue_redraw(); return
	if not e is InputEventMouseButton: return
	if e.pressed and e.button_index == MOUSE_BUTTON_WHEEL_UP: _zoom_at(e.position, 1.15); return
	if e.pressed and e.button_index == MOUSE_BUTTON_WHEEL_DOWN: _zoom_at(e.position, 1 / 1.15); return
	if e.button_index != MOUSE_BUTTON_LEFT: return
	if e.pressed:
		dragging = true; dragged = 0.0; return
	dragging = false
	if dragged > 4.0: return  # it was a pan, not a click
	var s := _scale()
	var x: float = (e.position.x - offset.x) / s
	var y: float = H - (e.position.y - offset.y) / s
	var best := -1
	var bd: float = max(0.6, 12.0 / s)  # about 12 pixels, whatever the zoom
	for i in range(0, cs.size(), 6):
		var d := Vector2(cs[i + 1] - x, cs[i + 2] - y).length()
		if d < bd: bd = d; best = int(cs[i])
	if best >= 0: _select(best)

func _select(n: int) -> void:
	selected = n
	life.text = sim.life(n)
	map.queue_redraw()
