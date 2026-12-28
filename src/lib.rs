//! Create: Design n' Decor by BBB (DrMangoTea, LopyLuna, Pepa; code MIT), commit f022793.
//! Standalone Horizon native mod connecting to `physblock::api`.

use mod_api::{
    self, BlockAndTintGetter, Direction, FaceSpritePicker, Hooks, Identifier, PickedFace,
    Registrar, RegistrationContext, SpritePick, SpriteSourceOutput,
};
use physblock::api;
use std::sync::Arc;

const SOURCE: &str = "dndecor:sheets";
const GRID: usize = 2;

const DYES: [&str; 16] = [
    "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray",
    "light_gray", "cyan", "purple", "blue", "brown", "green", "red", "black",
];
const STONES: [&str; 9] = [
    "stone", "packed_mud", "amethyst", "netherrack", "basalt", "blackstone",
    "weathered_limestone", "gabbro", "dolomite",
];

#[derive(Default)]
struct DesignNDecor;

#[mod_api::horizon_mod]
impl Hooks for DesignNDecor {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        for s in STONES {
            api::register_pillar(r, &format!("dndecor:{s}_pillar"));
        }
    }

    fn sprite_source_read(&self, _cx: &RegistrationContext, event: &mut mod_api::SpriteSourceReadEvent<'_>) {
        if &*event.source != SOURCE {
            return;
        }
        let mut out = vec![];
        for art in big() {
            let sheet = Identifier::parse(&format!("dndecor:textures/block/{art}_connected.png"))
                .ok()
                .and_then(|id| event.resources.read(&id))
                .and_then(|b| api::decode_png(&b));
            if let Some((w, h, sheet)) = sheet {
                cut(&mut out, &format!("dndecor:ct/{art}"), w, h, &sheet);
            }
        }
        event.output.extend(out);
    }

    fn register_face_sprite_pickers(&self, _cx: &RegistrationContext, event: &mut mod_api::RegisterFaceSpritePickersEvent<'_>) {
        let face = |art: &str| format!("dndecor:block/{art}");
        let whole = |art: &str| {
            std::iter::once(face(art))
                .chain((0..4).map(|q| format!("dndecor:ct/{art}/{q}")))
                .collect::<Vec<_>>()
        };
        let mut add = |how: Joined, block: &str, sprites: Vec<String>| {
            event.pickers.register(Arc::new(how), vec![format!("dndecor:{block}")], sprites);
        };
        for (block, art) in plain() {
            add(Joined::Whole, &block, whole(&art));
        }
        let plating = [whole("industrial_plating_block"), whole("industrial_plating_block_side")].concat();
        add(Joined::Whole, "industrial_plating_block", plating);
        for s in STONES {
            let with = |side: String| [whole(&stone(s, "cap")), vec![face(&side), face(&format!("{side}_connected"))]].concat();
            add(Joined::Layered, &format!("layered_{s}"), with(stone(s, "layered")));
            add(Joined::Pillar, &format!("{s}_pillar"), with(stone(s, "pillar")));
        }
    }
}

fn plain() -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = ["zinc_checker_tiles", "dark_metal_plating", "stone_metal", "small_deepslate_tiles"]
        .map(|n| (n.to_owned(), n.to_owned()))
        .into();
    for c in DYES {
        all.push((format!("{c}_dark_metal_plating"), format!("dark_metal/{c}")));
        all.extend(["stone_metal", "small_deepslate_tiles"].map(|n| (format!("{c}_{n}"), format!("{n}/{c}"))));
    }
    all
}

fn stone(stone: &str, what: &str) -> String {
    format!("palettes/stone_types/{what}/{stone}_cut_{what}")
}

fn big() -> Vec<String> {
    let mut all: Vec<String> = plain().into_iter().map(|(_, art)| art).collect();
    all.extend(["industrial_plating_block".to_owned(), "industrial_plating_block_side".to_owned()]);
    all.extend(STONES.map(|s| stone(s, "cap")));
    all
}

fn cut(out: &mut Vec<SpriteSourceOutput>, name: &str, w: usize, h: usize, sheet: &[u8]) {
    let (tw, th) = (w / GRID, h / GRID);
    for n in (0..GRID * GRID).filter(|_| tw > 0 && th > 0) {
        let (x, y) = (n % GRID * tw, n / GRID * th);
        let rgba: Vec<u8> = (y..y + th)
            .flat_map(|row| sheet[(row * w + x) * 4..(row * w + x + tw) * 4].iter().copied())
            .collect();
        if let Some(sprite) = Identifier::parse(&format!("{name}/{n}")).ok() {
            out.push(SpriteSourceOutput::Pixels { sprite, width: tw as u32, height: th as u32, rgba });
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Context {
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    tl: bool,
    tr: bool,
    bl: bool,
    br: bool,
}

fn dir_vec(d: Direction) -> [i32; 3] {
    match d {
        Direction::Down => [0, -1, 0],
        Direction::Up => [0, 1, 0],
        Direction::North => [0, 0, -1],
        Direction::South => [0, 0, 1],
        Direction::West => [-1, 0, 0],
        Direction::East => [1, 0, 0],
    }
}

fn add3(a: [i32; 3], b: [i32; 3]) -> [i32; 3] { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn sub3(a: [i32; 3], b: [i32; 3]) -> [i32; 3] { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn neg3(a: [i32; 3]) -> [i32; 3] { [-a[0], -a[1], -a[2]] }
fn dot3(a: [i32; 3], b: [i32; 3]) -> i32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn max3(a: [i32; 3]) -> i32 { a[0].max(a[1]).max(a[2]) }
fn clockwise(v: [i32; 3]) -> [i32; 3] { [-v[2], v[1], v[0]] }

fn conn(axis: &str, to: [i32; 3]) -> Option<&'static str> {
    match (axis, to) {
        ("y", [0, 0, -1]) | ("z", [0, 1, 0]) | ("x", [0, 1, 0]) => Some("north"),
        ("y", [0, 0, 1]) | ("z", [0, -1, 0]) | ("x", [0, -1, 0]) => Some("south"),
        ("y", [1, 0, 0]) | ("z", [1, 0, 0]) | ("x", [0, 0, 1]) => Some("east"),
        ("y", [-1, 0, 0]) | ("z", [-1, 0, 0]) | ("x", [0, 0, -1]) => Some("west"),
        _ => None,
    }
}

fn tile(first: u32, n: usize) -> SpritePick {
    let (x, y) = (n % 8, n / 8);
    let (u, v) = ((x % 4) as f32 / 4.0, (y % 4) as f32 / 4.0);
    SpritePick::Sprite { sprite: first + (y / 4 * 2 + x / 4) as u32, uv: [u, v, u + 0.25, v + 0.25] }
}

fn part(sprite: u32, n: usize, grid: usize) -> SpritePick {
    let size = 1.0 / grid as f32;
    let (u, v) = ((n % grid) as f32 * size, (n / grid) as f32 * size);
    SpritePick::Sprite { sprite, uv: [u, v, u + size, v + size] }
}

fn context(side: [i32; 3], joins: impl Fn([i32; 3]) -> bool) -> Context {
    let mut v = if side[1] == 0 { [0, 1, 0] } else { [0, 0, -1] };
    let mut h = if side[0] != 0 { [0, 0, 1] } else { [-1, 0, 0] };
    if max3(side) > 0 {
        h = neg3(h);
    }
    if side[1] < 0 {
        (h, v) = (neg3(h), neg3(v));
    }
    let [up, down, left, right] = [v, neg3(v), neg3(h), h].map(&joins);
    Context {
        up, down, left, right,
        tl: up && left && joins(sub3(v, h)),
        tr: up && right && joins(add3(v, h)),
        bl: down && left && joins(sub3(neg3(v), h)),
        br: down && right && joins(sub3(h, v)),
    }
}

fn omni(c: Context) -> usize {
    let n = |b: bool| i32::from(b);
    let (mut x, mut y) = (n(c.up) + 2 * n(c.down), n(c.left) + 2 * n(c.right));
    let borders = 4 - n(c.up) - n(c.down) - n(c.left) - n(c.right);
    match borders {
        0 => { x += n(c.tr) + 2 * n(c.tl); y += 2 * n(c.br) + n(c.bl); }
        1 if !c.right && (c.tl || c.bl) => (x, y) = (-1 + n(c.bl) + 2 * n(c.tl), 4),
        1 if !c.left && (c.tr || c.br) => (x, y) = (-1 + n(c.br) + 2 * n(c.tr), 5),
        1 if !c.down && (c.tl || c.tr) => (x, y) = (-1 + n(c.tl) + 2 * n(c.tr), 6),
        1 if !c.up && (c.bl || c.br) => (x, y) = (-1 + n(c.bl) + 2 * n(c.br), 7),
        2 if c.tl || c.tr || c.bl || c.br => x += 3,
        _ => {}
    }
    (x + 8 * y) as usize
}

fn kryppers(c: Context) -> usize {
    match (c.left, c.right) {
        (false, false) => 0,
        (true, true) => 1,
        (false, true) => 2,
        (true, false) => 3,
    }
}

fn rectangle(c: Context) -> usize {
    let x = [[0, 1], [3, 2]][usize::from(c.left)][usize::from(c.right)];
    let y = [[3, 0], [2, 1]][usize::from(c.up)][usize::from(c.down)];
    x + 4 * y
}

fn pillar(axis: [i32; 3], side: [i32; 3], joins: impl Fn([i32; 3], [i32; 3]) -> bool) -> Context {
    let positive = max3(side) > 0;
    let mut v = if side[1] == 0 { [0, 1, 0] } else { [0, 0, -1] };
    let mut h = if side[0] != 0 { [0, 0, 1] } else { [-1, 0, 0] };
    let along = dot3(side, axis) != 0;
    if axis[1] == 0 && !along {
        if side[1] == 0 {
            v = if axis[0] != 0 { [1, 0, 0] } else { [0, 0, -1] };
            h = if positive { [0, 1, 0] } else { [0, -1, 0] };
        } else if axis[0] != 0 {
            (h, v) = (clockwise(h), clockwise(v));
        }
    }
    if positive { h = neg3(h); }
    if side[1] < 0 { (h, v) = (neg3(h), neg3(v)); }
    let turned = !positive && (axis[0] != 0 && side[0] == 0 || axis[2] != 0 && side[2] == 0);
    let upright = axis[0] != 0 && side == [0, 0, -1] || axis[2] != 0 && side == [-1, 0, 0];
    let h = if turned { neg3(h) } else { h };
    let v = if turned && !upright { neg3(v) } else { v };
    let o = [0, 0, 0];
    let (up, down, left, right) = (joins(o, v), joins(o, neg3(v)), joins(neg3(h), o), joins(h, o));
    Context {
        up, down, left, right,
        tl: up && left && joins(neg3(h), v),
        tr: up && right && joins(h, v),
        bl: down && left && joins(neg3(h), neg3(v)),
        br: down && right && joins(h, neg3(v)),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Joined { Whole, Layered, Pillar }

impl FaceSpritePicker for Joined {
    fn pick(&self, face: &PickedFace<'_>, level: &dyn BlockAndTintGetter) -> SpritePick {
        if face.sprite != 0 && face.sprite != 5 {
            return SpritePick::Keep;
        }
        let (pos, side) = (face.pos, dir_vec(face.side));
        let at = |p: [i32; 3]| level.block_state(p);
        let same = |p: [i32; 3]| at(p).block() == face.state.block();
        if *self == Self::Pillar {
            let text = |p: [i32; 3], key: &str| at(p).property(face.metadata, key).ok().flatten().unwrap_or_default().to_owned();
            let axis_name = text(pos, "axis");
            let axis = match &*axis_name { "x" => [1, 0, 0], "z" => [0, 0, 1], _ => [0, 1, 0] };
            let end = dot3(side, axis) != 0;
            let open = |p: [i32; 3], to: [i32; 3]| conn(&axis_name, to).is_none_or(|key| text(p, key) == "true");
            let c = pillar(axis, side, |h, v| {
                let there = add3(add3(pos, h), v);
                same(there)
                    && text(there, "axis") == axis_name
                    && !(end && same(add3(there, side)))
                    && (h == [0, 0, 0] || open(pos, h))
                    && (v == [0, 0, 0] || open(pos, v) && open(there, neg3(v)))
            });
            return if end { tile(1, omni(c)) } else { part(6, rectangle(c), 4) };
        }
        let c = context(side, |d| same(add3(pos, d)) && !same(add3(add3(pos, d), side)));
        if *self == Self::Layered && face.sprite == 5 { part(6, kryppers(c), 2) } else { tile(face.sprite + 1, omni(c)) }
    }
}
