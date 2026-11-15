//! E3 paper fork, solo-blind version: the same seed run with and without a moon, shown side by
//! side as anonymous worlds L and R (side chosen by a seeded draw). The rater says what differs and
//! which world had tides; the page reveals the answers only after they finish. Throwaway.

use crate::batch::body_kinds;
use crate::svg::render;
use sim_core::body::{GrowthLimits, grow};
use sim_core::creature::Creature;
use sim_core::fixed::Sat;
use sim_core::record::Event;
use sim_core::rng::{EntityId, Purpose, draw};
use sim_core::{BodyMode, InitialWorldConfig, SimParams, World};
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const LEAVES: usize = 24;
const ROW: f64 = 34.0;

struct View {
    generations: u64,
    population: usize,
    founder_lines: usize,
    series: Vec<(u64, usize)>,
    tree: String,
    kinds: String,
}

fn thumb(c: &Creature, x: f64, y: f64, size: f64) -> String {
    let mut sat = Sat::default();
    let body = c.genome.body.as_ref().expect("bodies on");
    let tree = grow(body, &GrowthLimits::default(), &mut sat).expect("living bodies grow");
    render(&tree).replacen(
        r#"width="240" height="240""#,
        &format!(r#"x="{x:.1}" y="{y:.1}" width="{size}" height="{size}""#),
        1,
    )
}

fn lcp(a: &[EntityId], b: &[EntityId]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}

/// Draws the subtree of leaves lo..hi, joined to its parent at `px`; returns its y.
fn node(
    leaves: &[(Vec<EntityId>, usize)],
    lo: usize,
    hi: usize,
    px: f64,
    xs: &dyn Fn(usize) -> f64,
    cs: &[Creature],
    out: &mut String,
) -> f64 {
    if hi - lo == 1 {
        let (chain, i) = &leaves[lo];
        let (x, y) = (xs(chain.len()), 14.0 + ROW * lo as f64 + ROW / 2.0);
        let _ = write!(
            out,
            r##"<line x1="{px:.1}" y1="{y:.1}" x2="{x:.1}" y2="{y:.1}" stroke="#444"/>"##
        );
        out.push_str(&thumb(&cs[*i], x + 2.0, y - ROW / 2.0 + 2.0, ROW - 4.0));
        return y;
    }
    let split = (lo..hi - 1)
        .map(|i| lcp(&leaves[i].0, &leaves[i + 1].0))
        .min()
        .unwrap();
    let x = xs(split);
    let mut ys = Vec::new();
    let mut start = lo;
    for i in lo..hi - 1 {
        if lcp(&leaves[i].0, &leaves[i + 1].0) == split {
            ys.push(node(leaves, start, i + 1, x, xs, cs, out));
            start = i + 1;
        }
    }
    ys.push(node(leaves, start, hi, x, xs, cs, out));
    let (y0, y1) = (ys[0], ys[ys.len() - 1]);
    let y = (y0 + y1) / 2.0;
    let _ = write!(
        out,
        r##"<line x1="{x:.1}" y1="{y0:.1}" x2="{x:.1}" y2="{y1:.1}" stroke="#444"/><line x1="{px:.1}" y1="{y:.1}" x2="{x:.1}" y2="{y:.1}" stroke="#444"/>"##
    );
    y
}

fn run(seed: u64, cfg: InitialWorldConfig, generations: u64) -> View {
    let mut w = World::new(
        seed,
        cfg,
        SimParams {
            bodies: BodyMode::On,
            ..SimParams::default()
        },
    );
    let mut parent: HashMap<EntityId, EntityId> = HashMap::new();
    let mut series = Vec::new();
    let gens = |w: &World| w.stats().generations(w.tick()).unwrap_or(0);
    while !w.creatures().is_empty() && gens(&w) < generations {
        w.advance(500);
        series.push((gens(&w), w.creatures().len()));
        for e in w.drain_events() {
            if let Event::Birth { id, parent: p, .. } = e {
                parent.insert(id, p);
            }
        }
        // Keep only ancestors of the living, so memory stays flat over long runs.
        if series.len() % 20 == 0 {
            let mut keep = HashMap::new();
            for c in w.creatures() {
                let mut id = c.id;
                while let Some(&p) = parent.get(&id) {
                    if keep.insert(id, p).is_some() {
                        break;
                    }
                    id = p;
                }
            }
            parent = keep;
        }
    }
    let cs = w.creatures();
    let mut chains: Vec<(Vec<EntityId>, usize)> = cs
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let mut chain = vec![c.id];
            while let Some(&p) = parent.get(chain.last().unwrap()) {
                chain.push(p);
            }
            chain.reverse();
            (chain, i)
        })
        .collect();
    chains.sort();
    let founder_lines = chains
        .iter()
        .map(|(ch, _)| ch[0])
        .collect::<BTreeSet<_>>()
        .len();
    let n = chains.len();
    let leaves: Vec<(Vec<EntityId>, usize)> = (0..LEAVES.min(n))
        .map(|k| chains[k * n / LEAVES.min(n)].clone())
        .collect();

    let mut tree = String::new();
    if !leaves.is_empty() {
        let max = leaves.iter().map(|(c, _)| c.len()).max().unwrap() as f64;
        let (left, width) = (10.0, 330.0);
        let xs = |d: usize| left + width * d as f64 / max;
        let h = 14.0 + ROW * leaves.len() as f64 + 24.0;
        let mut body = String::new();
        node(&leaves, 0, leaves.len(), left, &xs, cs, &mut body);
        let _ = write!(
            tree,
            r##"<svg viewBox="0 0 380 {h:.0}" width="100%" role="img" aria-label="tree of life"><text x="{left}" y="10" font-size="10" fill="#666">founders</text><text x="{:.0}" y="10" font-size="10" fill="#666" text-anchor="end">today</text>{body}<text x="190" y="{:.0}" font-size="10" fill="#666" text-anchor="middle">generations →</text></svg>"##,
            left + width,
            h - 6.0
        );
    } else {
        tree.push_str("<p>Life died out.</p>");
    }

    let mut kinds = String::from(
        "<table><tr><th></th><th>share</th><th>size</th><th>eats</th><th>moves</th><th>body</th><th>likes</th></tr>",
    );
    for k in body_kinds(cs) {
        let m = &k.mean;
        let eats = match m[1] {
            d if d < 0.3 => "plants",
            d if d < 0.7 => "plants + prey",
            _ => "prey",
        };
        let eats = if m[5] > 0.5 && m[1] < 0.7 {
            format!("{eats}, tough plants")
        } else {
            eats.to_string()
        };
        let moves = match m[3] {
            s if s < 0.4 => "walks",
            s if s > 0.6 => "swims",
            _ => "walks + swims",
        };
        let armour = if m[4] > 0.1 { "armoured" } else { "soft" };
        let likes = match m[2] {
            t if t < 0.0 => "cold",
            t if t < 12.0 => "mild",
            _ => "warm",
        };
        let pic = thumb(&cs[k.example], 0.0, 0.0, 40.0);
        let _ = write!(
            kinds,
            "<tr><td>{pic}</td><td>{:.0}%</td><td>{:.1}</td><td>{eats}</td><td>{moves}</td><td>{armour}</td><td>{likes}</td></tr>",
            k.share_pct, m[0]
        );
    }
    kinds.push_str("</table>");
    View {
        generations: gens(&w),
        population: cs.len(),
        founder_lines,
        series,
        tree,
        kinds,
    }
}

fn chart(series: &[(u64, usize)], gmax: u64, pmax: usize) -> String {
    let pts: String = series
        .iter()
        .map(|&(g, p)| {
            format!(
                "{:.1},{:.1} ",
                10.0 + 360.0 * g as f64 / gmax.max(1) as f64,
                70.0 - 60.0 * p as f64 / pmax.max(1) as f64
            )
        })
        .collect();
    format!(
        r##"<svg viewBox="0 0 380 80" width="100%" role="img" aria-label="population over time"><line x1="10" y1="70" x2="370" y2="70" stroke="#bbb"/><polyline points="{pts}" fill="none" stroke="#2471a3" stroke-width="1.5"/><text x="10" y="9" font-size="10" fill="#666">population (max {pmax})</text></svg>"##
    )
}

pub fn fork_pairs(
    cfg: InitialWorldConfig,
    first_seed: u64,
    pairs: u64,
    generations: u64,
    dir: &str,
) {
    let jobs: Vec<(u64, bool)> = (first_seed..first_seed + pairs)
        .flat_map(|s| [(s, true), (s, false)])
        .collect();
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    println!(
        "{} worlds on {threads} threads, {generations} generations",
        jobs.len()
    );
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(&(seed, moon)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let c = if moon {
                        cfg.clone()
                    } else {
                        InitialWorldConfig {
                            moon: None,
                            ..cfg.clone()
                        }
                    };
                    let v = run(seed, c, generations);
                    eprintln!("  seed {seed} moon {moon}: population {}", v.population);
                    done.lock().unwrap().push(((seed, moon), v));
                }
            });
        }
    });
    let mut views: HashMap<(u64, bool), View> = done.into_inner().unwrap().into_iter().collect();

    let mut sections = String::new();
    let mut key = String::new();
    let mut key_txt = String::from("pair seed moon-side   (do not look before rating)\n");
    for (p, seed) in (first_seed..first_seed + pairs).enumerate() {
        let moon = views.remove(&(seed, true)).unwrap();
        let none = views.remove(&(seed, false)).unwrap();
        let swap = draw(seed, EntityId::world(), 0, Purpose::Decide, 92) & 1 == 1;
        let (l, r, side) = if swap {
            (&none, &moon, 'R')
        } else {
            (&moon, &none, 'L')
        };
        key.push(side);
        let _ = writeln!(key_txt, "{:>4} {seed:>4} {side}", p + 1);
        let gmax = l.generations.max(r.generations);
        let pmax = l
            .series
            .iter()
            .chain(&r.series)
            .map(|x| x.1)
            .max()
            .unwrap_or(1);
        let col = |name: char, v: &View| {
            format!(
                "<div class=w><h3>World {name}</h3><p class=s>{} creatures today · {} founder lines survive · {} generations</p><h4>Tree of life (24 living creatures, traced back)</h4>{}<h4>Kinds today</h4>{}<h4>Population over time</h4>{}</div>",
                v.population,
                v.founder_lines,
                v.generations,
                v.tree,
                v.kinds,
                chart(&v.series, gmax, pmax)
            )
        };
        let n = p + 1;
        let _ = write!(
            sections,
            r#"<section><h2>Pair {n} of {pairs}</h2><div class=pair>{}{}</div>
<div class=q><label for=d{n}><b>What are the biggest differences between L and R?</b> Up to 3, most important first.</label>
<textarea id=d{n} data-k=d{n}></textarea>
<fieldset><legend>Which world had a moon (tides)?</legend><label><input type=radio name=m{n} value=L data-k=m{n}> L</label> <label><input type=radio name=m{n} value=R data-k=m{n}> R</label> <label><input type=radio name=m{n} value=? data-k=m{n}> can't tell</label></fieldset>
<fieldset><legend>Do you want to know <i>why</i> they differ?</legend><label><input type=radio name=y{n} value=yes data-k=y{n}> yes</label> <label><input type=radio name=y{n} value=no data-k=y{n}> no</label></fieldset></div></section>
"#,
            col('L', l),
            col('R', r)
        );
    }
    let hidden: String = key.bytes().map(|b| format!("{b:02x}")).collect();
    let page = PAGE
        .replace("{{SECTIONS}}", &sections)
        .replace("{{KEY}}", &hidden)
        .replace("{{N}}", &pairs.to_string());
    std::fs::create_dir_all(dir).expect("create output folder");
    std::fs::write(format!("{dir}/pairs.html"), page).expect("write page");
    std::fs::write(format!("{dir}/answer-key.txt"), key_txt).expect("write key");
    println!("wrote {dir}/pairs.html and {dir}/answer-key.txt");
}

const PAGE: &str = r#"<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><title>Two worlds</title>
<style>
body{font:15px/1.45 system-ui,sans-serif;margin:16px;background:#fff;color:#111;max-width:1200px}
h1{font-size:22px;margin:0 0 6px}h2{font-size:18px;margin:28px 0 8px;border-top:2px solid #ddd;padding-top:16px}
h3{margin:0 0 2px;font-size:17px}h4{margin:12px 0 4px;font-size:13px;color:#555;text-transform:uppercase;letter-spacing:.04em}
.pair{display:grid;grid-template-columns:1fr 1fr;gap:16px}@media(max-width:800px){.pair{grid-template-columns:1fr}}
.w{border:1px solid #ddd;border-radius:8px;padding:10px;min-width:0}.s{margin:0;color:#555;font-size:13px}
table{border-collapse:collapse;font-size:13px;width:100%}td,th{padding:2px 6px;text-align:left;border-bottom:1px solid #eee}th{color:#666;font-weight:500}
.q{background:#f6f6f6;border-radius:8px;padding:10px;margin-top:10px}textarea{width:100%;min-height:60px;font:inherit;box-sizing:border-box}
fieldset{border:0;padding:4px 0;margin:0}legend{font-weight:600;padding:0}button{font:600 15px system-ui;padding:8px 16px;cursor:pointer}
#out{white-space:pre-wrap;background:#f4f4f4;padding:10px;border-radius:6px;display:none}
</style>
<h1>Two worlds, one difference</h1>
<p>Each pair below is the same planet, started the same way with the same first creatures. The only thing changed is that one of the two has a <b>moon</b>, which makes tides. Everything else, life worked out on its own.</p>
<p>For each pair, look at the two worlds, write down what differs, and guess which one had the moon. Your answers save in this browser as you go. When you've done all {{N}}, press Finish to see how you did.</p>
{{SECTIONS}}
<p><button id=done>Finish and show answers</button> <span id=left></span></p>
<div id=out></div>
<script>
const KEY=(h=>h.match(/../g).map(x=>String.fromCharCode(parseInt(x,16))).join(''))("{{KEY}}"),N=KEY.length;
const save=()=>{try{const s={};document.querySelectorAll('[data-k]').forEach(e=>{if(e.type==='radio'){if(e.checked)s[e.dataset.k]=e.value}else s[e.dataset.k]=e.value});localStorage.setItem('e3',JSON.stringify(s))}catch(e){}};
try{const s=JSON.parse(localStorage.getItem('e3')||'{}');document.querySelectorAll('[data-k]').forEach(e=>{const v=s[e.dataset.k];if(v===undefined)return;if(e.type==='radio')e.checked=e.value===v;else e.value=v})}catch(e){}
document.addEventListener('input',save);document.addEventListener('change',save);
const val=n=>(document.querySelector('input[name='+n+']:checked')||{}).value;
document.getElementById('done').onclick=()=>{
 const miss=[];for(let i=1;i<=N;i++)if(!val('m'+i)||!val('y'+i))miss.push(i);
 if(miss.length){document.getElementById('left').textContent='Answer both questions for pair(s) '+miss.join(', ');return}
 let right=0,why=0,lines=[];
 for(let i=1;i<=N;i++){const g=val('m'+i),ok=g===KEY[i-1];right+=ok;why+=val('y'+i)==='yes';
  lines.push('Pair '+i+': guessed '+g+', moon was '+KEY[i-1]+(ok?'  ✓':'  ✗')+'  | want why: '+val('y'+i)+'\n  differences: '+document.getElementById('d'+i).value.replace(/\n/g,' / '))}
 const out=document.getElementById('out');out.style.display='block';
 out.textContent='Found the moon world in '+right+' of '+N+' pairs (bar: 7 of 10). Wanted to know why in '+why+' of '+N+'.\n\n'+lines.join('\n');
 out.scrollIntoView()};
</script>
"#;
