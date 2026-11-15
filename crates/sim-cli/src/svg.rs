//! E4 silhouettes (design entry #35): grown bodies as single-colour SVGs, and the blind grouping set.
//! The renderer is throwaway; the grammar (sim-core `body`) is kept.

use sim_core::body::{BodyTree, Function, GrowthLimits, grow};
use sim_core::fixed::{Fx, Sat};
use sim_core::record::Event;
use sim_core::rng::{EntityId, Purpose, below, draw};
use sim_core::{BodyMode, InitialWorldConfig, SimParams, World};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

fn f(v: Fx) -> f64 {
    v.raw() as f64 / 65536.0
}

/// One part as SVG. Every part is a shape along its axis from (x, y) at `angle`.
fn part_svg(out: &mut String, fun: Function, x: f64, y: f64, a: f64, len: f64, wid: f64) {
    let (c, s) = (a.to_radians().cos(), a.to_radians().sin());
    let (ex, ey) = (x + c * len, y + s * len);
    let (mx, my) = ((x + ex) / 2.0, (y + ey) / 2.0);
    let ellipse = |out: &mut String, ry: f64| {
        let _ = write!(
            out,
            r#"<ellipse cx="{mx:.3}" cy="{my:.3}" rx="{:.3}" ry="{:.3}" transform="rotate({a:.2} {mx:.3} {my:.3})"/>"#,
            len / 2.0,
            ry.max(0.03)
        );
    };
    match fun {
        Function::Core | Function::Segment | Function::Mouth => ellipse(out, len * wid / 2.0),
        Function::Shell => ellipse(out, len * wid * 0.7),
        Function::Limb => ellipse(out, len * wid / 4.0),
        Function::Fin => {
            // Triangle: wide at the base, pointed at the tip.
            let (px, py) = (-s * len * wid / 2.0, c * len * wid / 2.0);
            let _ = write!(
                out,
                r#"<polygon points="{:.3},{:.3} {:.3},{:.3} {ex:.3},{ey:.3}"/>"#,
                x + px,
                y + py,
                x - px,
                y - py
            );
        }
        Function::Sensor => {
            let _ = write!(
                out,
                r#"<line x1="{x:.3}" y1="{y:.3}" x2="{ex:.3}" y2="{ey:.3}" stroke="currentColor" stroke-width="{:.3}"/><circle cx="{ex:.3}" cy="{ey:.3}" r="{:.3}"/>"#,
                (len * 0.06).max(0.03),
                (len * wid / 2.0).max(0.06)
            );
        }
    }
}

pub fn render(tree: &BodyTree) -> String {
    let mut body = String::new();
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in &tree.parts {
        let (x, y, a, len, wid) = (f(p.x), f(p.y), f(p.angle), f(p.length), f(p.width));
        let r = len * wid.max(0.5);
        let (ex, ey) = (
            x + a.to_radians().cos() * len,
            y + a.to_radians().sin() * len,
        );
        x0 = x0.min(x.min(ex) - r);
        y0 = y0.min(y.min(ey) - r);
        x1 = x1.max(x.max(ex) + r);
        y1 = y1.max(y.max(ey) + r);
        part_svg(&mut body, p.function, x, y, a, len, wid);
    }
    // Square view box around the body, so every silhouette is shown at a comparable framing.
    let side = (x1 - x0).max(y1 - y0) * 1.05;
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="240" height="240" viewBox="{:.3} {:.3} {side:.3} {side:.3}"><rect x="{:.3}" y="{:.3}" width="{side:.3}" height="{side:.3}" fill="#fff"/><g fill="#1b1b1b" color="#1b1b1b">{body}</g></svg>"##,
        cx - side / 2.0,
        cy - side / 2.0,
        cx - side / 2.0,
        cy - side / 2.0
    )
}

/// `silhouettes`: `lineages` × `per` creatures that evolved in one world (bodies on), shuffled
/// file names, answer key kept separately.
///
/// A lineage is a clade: everyone alive descended from one ancestor. Clades are taken at the
/// shallowest split (fewest generations from the founders) where `lineages` clades each have at
/// least `per` living members, so the lineages are as old as the world allows. Members are spread
/// evenly through each clade.
pub fn silhouettes(
    seed: u64,
    cfg: InitialWorldConfig,
    generations: u64,
    lineages: usize,
    per: usize,
    dir: &str,
) {
    let mut w = World::new(
        seed,
        cfg,
        SimParams {
            bodies: BodyMode::On,
            ..SimParams::default()
        },
    );
    let mut parent: HashMap<EntityId, EntityId> = HashMap::new();
    while !w.creatures().is_empty() && w.stats().generations(w.tick()).unwrap_or(0) < generations {
        w.advance(500);
        for e in w.drain_events() {
            if let Event::Birth { id, parent: p, .. } = e {
                parent.insert(id, p);
            }
        }
    }
    // Ancestor chain of every living creature, indexed by depth (0 = founder).
    let chains: Vec<Vec<EntityId>> = w
        .creatures()
        .iter()
        .map(|c| {
            let mut chain = vec![c.id];
            while let Some(&p) = parent.get(chain.last().unwrap()) {
                chain.push(p);
            }
            chain.reverse();
            chain
        })
        .collect();
    let max_depth = chains.iter().map(Vec::len).min().unwrap_or(0);
    let clades = (0..max_depth).find_map(|d| {
        let mut by: BTreeMap<EntityId, Vec<usize>> = BTreeMap::new();
        for (i, ch) in chains.iter().enumerate() {
            by.entry(ch[d]).or_default().push(i);
        }
        let mut big: Vec<Vec<usize>> = by.into_values().filter(|v| v.len() >= per).collect();
        big.sort_by_key(|v| std::cmp::Reverse(v.len()));
        (big.len() >= lineages).then_some((d, big))
    });
    let Some((depth, clades)) = clades else {
        println!("no split with {lineages} clades of {per}+ living members; try another --seed");
        return;
    };
    let lim = GrowthLimits::default();
    let mut sat = Sat::default();
    let mut all: Vec<(u32, BodyTree)> = Vec::new();
    for (l, members) in clades.iter().take(lineages).enumerate() {
        let step = members.len() / per;
        for &i in members.iter().step_by(step).take(per) {
            let body = w.creatures()[i].genome.body.as_ref().expect("bodies on");
            all.push((
                l as u32,
                grow(body, &lim, &mut sat).expect("living bodies grow"),
            ));
        }
    }
    println!(
        "{} generations, population {}; lineages split {depth} generations after the founders",
        w.stats().generations(w.tick()).unwrap_or(0),
        w.creatures().len()
    );
    write_set(seed, &all, dir);
}

/// Shuffle, name files 01.svg …, and keep the lineage of each in a separate key.
fn write_set(seed: u64, all: &[(u32, BodyTree)], dir: &str) {
    std::fs::create_dir_all(dir).expect("create output folder");
    let mut order: Vec<usize> = (0..all.len()).collect();
    for i in (1..order.len()).rev() {
        let j = below(
            draw(seed, EntityId::world(), i as u64, Purpose::Decide, 91),
            i as u64 + 1,
        ) as usize;
        order.swap(i, j);
    }
    let mut key = String::from("file lineage parts   (do not show raters)\n");
    let mut cells = String::new();
    let mut lineages = Vec::new();
    for (k, &i) in order.iter().enumerate() {
        let (lineage, tree) = &all[i];
        let name = format!("{:02}", k + 1);
        std::fs::write(format!("{dir}/{name}.svg"), render(tree)).expect("write svg");
        let _ = writeln!(key, "{name}.svg {:>7} {:>5}", lineage, tree.parts.len());
        let _ = writeln!(
            cells,
            "<button class=c data-i={k}><img src=\"{name}.svg\" alt=\"creature {name}\"><span>{name}</span><b></b></button>"
        );
        lineages.push(lineage.to_string());
    }
    // The key is in the page (hex-encoded so it is not readable at a glance); the score shows only
    // after the rater finishes. ponytail: fine for self-rating; give strangers a copy without it.
    let hidden: String = lineages
        .join(",")
        .bytes()
        .map(|b| format!("{b:02x}"))
        .collect();
    let sheet = SHEET
        .replace("{{CELLS}}", &cells)
        .replace("{{KEY}}", &hidden);
    std::fs::write(format!("{dir}/answer-key.txt"), key).expect("write key");
    std::fs::write(format!("{dir}/sheet.html"), sheet).expect("write sheet");
    println!(
        "wrote {} silhouettes, {dir}/sheet.html and {dir}/answer-key.txt",
        all.len()
    );
}

/// Rating page: pick a group, click creatures to put them in it, then finish to see the adjusted
/// Rand index against the true lineages (E4 pass per rater: ARI ≥ 0.5).
const SHEET: &str = r#"<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><title>Creature grouping</title>
<style>
:root{--bg:#fff;--fg:#111;--mut:#666;--line:#ddd}
body{font:15px/1.45 system-ui,sans-serif;margin:16px;background:var(--bg);color:var(--fg);max-width:1100px}
h1{font-size:20px;margin:0 0 6px}p{margin:6px 0;color:#333}
#bar{position:sticky;top:0;background:var(--bg);padding:8px 0;border-bottom:1px solid var(--line);z-index:1;display:flex;flex-wrap:wrap;gap:6px;align-items:center}
.g{font:600 15px system-ui;padding:6px 12px;border-radius:6px;border:2px solid transparent;cursor:pointer;color:#fff}
.g[aria-pressed=true]{border-color:#111;outline:2px solid #fff;outline-offset:-4px}
#grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(130px,1fr));gap:8px;margin-top:10px}
.c{position:relative;background:#fff;border:3px solid var(--line);border-radius:8px;padding:4px;cursor:pointer}
.c img{width:100%;display:block}.c span{position:absolute;left:6px;top:4px;font-size:12px;color:var(--mut)}
.c b{position:absolute;right:6px;top:4px;font-size:16px;color:#fff;padding:0 6px;border-radius:4px}
textarea{width:100%;min-height:70px;font:inherit}button.main{font:600 15px system-ui;padding:8px 16px;cursor:pointer}
#out{white-space:pre-wrap;background:#f4f4f4;padding:10px;border-radius:6px;display:none}
</style>
<h1>Group these 30 creatures</h1>
<p>Some of these creatures are related. Sort them into the groups you think they belong to, by shape alone. Use as many groups as you see (2 to 6).</p>
<p>Pick a group colour, then click creatures to put them in it. Click a creature again with the same colour to take it out.</p>
<div id=bar></div>
<div id=grid>
{{CELLS}}</div>
<p><label for=why><b>Which one would you follow, and why?</b></label></p>
<textarea id=why placeholder="Number and reason"></textarea>
<p><button class=main id=done>Finish and show score</button> <span id=left></span></p>
<div id=out></div>
<script>
const KEY=(h=>h.match(/../g).map(x=>String.fromCharCode(parseInt(x,16))).join(''))("{{KEY}}").split(',');
const COL=['#c0392b','#2471a3','#1e8449','#b9770e','#7d3c98','#555'],NAMES='ABCDEF';
let cur=0;const pick=new Array(30).fill(null);
const bar=document.getElementById('bar');
COL.forEach((c,i)=>{const b=document.createElement('button');b.className='g';b.style.background=c;b.textContent='Group '+NAMES[i];
 b.onclick=()=>{cur=i;draw()};bar.appendChild(b)});
document.querySelectorAll('.c').forEach(el=>el.onclick=()=>{const i=+el.dataset.i;pick[i]=pick[i]===cur?null:cur;draw()});
function draw(){bar.querySelectorAll('.g').forEach((b,i)=>b.setAttribute('aria-pressed',i===cur));
 document.querySelectorAll('.c').forEach(el=>{const g=pick[+el.dataset.i];el.style.borderColor=g===null?'':COL[g];
  const t=el.querySelector('b');t.textContent=g===null?'':NAMES[g];t.style.background=g===null?'':COL[g]});
 const n=pick.filter(x=>x===null).length;document.getElementById('left').textContent=n?n+' not placed yet':''}
const c2=n=>n*(n-1)/2;
function ari(a,b){const t={},ra={},rb={};a.forEach((x,i)=>{const k=x+'|'+b[i];t[k]=(t[k]||0)+1;ra[x]=(ra[x]||0)+1;rb[b[i]]=(rb[b[i]]||0)+1});
 const s=Object.values(t).reduce((p,v)=>p+c2(v),0),sa=Object.values(ra).reduce((p,v)=>p+c2(v),0),sb=Object.values(rb).reduce((p,v)=>p+c2(v),0);
 const e=sa*sb/c2(a.length),m=(sa+sb)/2;return m===e?1:(s-e)/(m-e)}
document.getElementById('done').onclick=()=>{
 if(pick.some(x=>x===null)){document.getElementById('left').textContent='Place every creature first ('+pick.filter(x=>x===null).length+' left)';return}
 const r=ari(pick.map(String),KEY),out=document.getElementById('out');
 out.style.display='block';
 out.textContent='Adjusted Rand index: '+r.toFixed(3)+(r>=0.5?'  (meets the 0.5 bar)':'  (below the 0.5 bar)')+
  '\nYour groups: '+pick.map((g,i)=>String(i+1).padStart(2,'0')+NAMES[g]).join(' ')+
  '\nTrue lineages: '+KEY.map((g,i)=>String(i+1).padStart(2,'0')+':'+g).join(' ')+
  '\nWould follow: '+document.getElementById('why').value;
 out.scrollIntoView()};
draw();
</script>
"#;
