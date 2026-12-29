//! Create: Design n' Decor by BBB (DrMangoTea, LopyLuna, Pepa; code MIT), commit f022793.
//! Standalone Horizon native mod connecting to `physblock::api`.

use mod_api::{
    self, BlockAndTintGetter, BlockPart, BlockState, BlockUpdateFlags, Direction,
    FaceSpritePicker, Hooks, Identifier, InteractionResult, PickedFace, Registrar,
    RegistrationContext, ServerHost, SoundSource, SpritePick, SpriteSourceOutput,
};
use physblock::api::{
    self, State,
    kinetics::{Cog, KineticBlock, Part},
};
use std::sync::Arc;

const SOURCE: &str = "dndecor:sheets";
const GRID: usize = 2;

const DYES: [&str; 16] = [
    "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray",
    "light_gray", "cyan", "purple", "blue", "brown", "green", "red", "black",
];
const METALS: [&str; 8] = [
    "brass", "andesite", "zinc", "copper", "industrial", "gold", "iron", "netherite",
];
const STONES: [&str; 9] = [
    "stone", "packed_mud", "amethyst", "netherrack", "basalt", "blackstone",
    "weathered_limestone", "gabbro", "dolomite",
];
const ALL_MILL_STONES: [&str; 22] = [
    "stone", "packed_mud", "amethyst", "netherrack", "basalt", "blackstone",
    "weathered_limestone", "gabbro", "dolomite", "granite", "diorite", "calcite",
    "dripstone", "deepslate", "tuff", "limestone", "scoria", "scorchia",
    "asurine", "crimsite", "ochrum", "veridium",
];
const BOLT_TYPES: [&str; 4] = ["cross", "dash", "dot", "flat"];
const BOLT_ROTS: [&str; 8] = ["0", "45", "90", "135", "180", "225", "270", "315"];

#[derive(Default)]
struct DesignNDecor;

#[mod_api::horizon_mod]
impl Hooks for DesignNDecor {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        // 1. Connected pillars (stones, large metal girders, sheet metals)
        for s in STONES {
            api::register_pillar(r, &format!("dndecor:{s}_pillar"));
        }
        api::register_pillar(r, "dndecor:large_metal_girder");
        for c in DYES {
            api::register_pillar(r, &format!("dndecor:{c}_large_metal_girder"));
            api::register_pillar(r, &format!("dndecor:{c}_sheet_metal"));
        }
        for m in METALS {
            api::register_pillar(r, &format!("dndecor:{m}_sheet_metal"));
        }

        // 2. Kinetic cogwheels (dark metal, industrial, and 16 dyed variants of all 4)
        for (name, large) in [
            ("dark_metal_cogwheel", false),
            ("large_dark_metal_cogwheel", true),
            ("industrial_cogwheel", false),
            ("large_industrial_cogwheel", true),
        ] {
            register_cog(r, name, large);
        }
        for c in DYES {
            register_cog(r, &format!("{c}_cogwheel"), false);
            register_cog(r, &format!("{c}_large_cogwheel"), true);
            register_cog(r, &format!("{c}_industrial_cogwheel"), false);
            register_cog(r, &format!("{c}_large_industrial_cogwheel"), true);
        }

        // 3. Kinetic flywheels & large fans
        register_free_spin(r, "large_fan");
        for c in DYES {
            register_free_spin(r, &format!("{c}_flywheel"));
            register_free_spin(r, &format!("{c}_large_fan"));
        }

        // 4. Stone-type millstones & crushing wheels
        for s in ALL_MILL_STONES {
            let mill = format!("dndecor:{s}_millstone");
            let inner = format!("dndecor:block/{s}_millstone/inner");
            KineticBlock::new(&mill)
                .bottom_shaft()
                .cog(Cog::Small)
                .stress_impact(4.0)
                .part(Part::fixed(&inner).cog_phase())
                .register(r);

            let wheel = format!("dndecor:{s}_crushing_wheel");
            let model = format!("dndecor:block/{s}_crushing_wheel/block");
            KineticBlock::new(&wheel)
                .stress_impact(8.0)
                .part(Part::along_axis(&model))
                .register(r);
        }

        // 5. Structural metalwork & interactive blocks
        let beam_k = r.block_key("dndecor:beam");
        r.block_part(beam_k, BeamPart);
        api::wrench::on_use("dndecor:beam", |host, u| {
            let cur = u.state.get("beam").unwrap_or("both");
            let next = match u.face {
                Direction::Up => if cur == "top" { "both" } else { "top" },
                Direction::Down => if cur == "bottom" { "both" } else { "bottom" },
                _ => return false,
            };
            set_state(host, u.level, u.pos, &u.state.with("beam", next));
            play_wrench(host, u.level, u.pos);
            true
        });

        let dg_k = r.block_key("dndecor:diagonal_girder");
        r.block_part(dg_k, DiagonalGirderPart);
        api::wrench::on_use("dndecor:diagonal_girder", |host, u| {
            let up = !u.state.is("facing_up");
            set_state(host, u.level, u.pos, &u.state.with("facing_up", word(up)));
            play_wrench(host, u.level, u.pos);
            true
        });

        let ms_k = r.block_key("dndecor:metal_support");
        r.block_part(ms_k, MetalSupportPart);
        let dms_k = r.block_key("dndecor:diagonal_metal_support");
        r.block_part(dms_k, FacingHorizontalPart { opposite: true });
        let bs_k = r.block_key("dndecor:breaker_switch");
        r.block_part(bs_k, FaceAttachedPart { sound: true, extended: false });
        let sl_k = r.block_key("dndecor:stepped_lever");
        r.block_part(sl_k, FaceAttachedPart { sound: true, extended: false });
        let tp_k = r.block_key("dndecor:text_plate");
        r.block_part(tp_k, FaceAttachedPart { sound: false, extended: true });

        let c_k = r.block_key("dndecor:container");
        r.block_part(c_k, HorizontalAxisPart);
        for c in DYES {
            let k1 = r.block_key(&format!("dndecor:{c}_container"));
            r.block_part(k1, HorizontalAxisPart);
            let k2 = r.block_key(&format!("dndecor:solid_{c}_container"));
            r.block_part(k2, HorizontalAxisPart);
            let db_k = r.block_key(&format!("dndecor:{c}_display_board"));
            r.block_part(db_k, DisplayBoardPart);
            let v_k = r.block_key(&format!("dndecor:{c}_velvet_block"));
            r.block_part(v_k, VelvetPart);
        }

        for m in METALS {
            let lamp_id = format!("dndecor:{m}_lamp");
            let lk = r.block_key(&lamp_id);
            r.block_part(lk, LampPart);
            api::wrench::on_use(&lamp_id, |host, u| {
                let lit = !u.state.is("lit");
                set_state(host, u.level, u.pos, &u.state.with("lit", word(lit)));
                play_wrench(host, u.level, u.pos);
                true
            });

            let fl_id = format!("dndecor:{m}_frontlight");
            let fk = r.block_key(&fl_id);
            r.block_part(fk, FrontlightPart);
            api::wrench::on_use(&fl_id, |host, u| {
                let blk_face = u.state.facing().unwrap_or(Direction::North);
                let next = if axis_of(u.face) == axis_of(blk_face) {
                    u.state.with("rotated", word(!u.state.is("rotated")))
                } else {
                    let nxt = match u.state.get("additive").unwrap_or("top") {
                        "empty" => "top",
                        "top" => "grate",
                        _ => "empty",
                    };
                    u.state.with("additive", nxt)
                };
                set_state(host, u.level, u.pos, &next);
                play_wrench(host, u.level, u.pos);
                true
            });

            let cw_id = format!("dndecor:{m}_catwalk");
            let cwk = r.block_key(&cw_id);
            r.block_part(cwk, CatwalkPart);
            api::wrench::on_use(&cw_id, |host, u| {
                let cur_l = u.state.get("layer").and_then(|v| v.parse::<i32>().ok()).unwrap_or(8);
                let next_l = (cur_l % 8) + 1;
                set_state(host, u.level, u.pos, &u.state.with("layer", &next_l.to_string()));
                play_wrench(host, u.level, u.pos);
                true
            });

            let bl_id = format!("dndecor:{m}_boiler");
            let blk = r.block_key(&bl_id);
            r.block_part(blk, BoilerPart);
            api::wrench::on_use(&bl_id, |host, u| {
                let cur_sz = u.state.get("size").unwrap_or("small");
                let next_sz = match cur_sz {
                    "small" => "normal",
                    "normal" => "medium",
                    "medium" => "large",
                    _ => "small",
                };
                set_state(host, u.level, u.pos, &u.state.with("size", next_sz));
                play_wrench(host, u.level, u.pos);
                true
            });

            for bt in BOLT_TYPES {
                let bolt_id = format!("dndecor:{m}_{bt}_bolt");
                let btk = r.block_key(&bolt_id);
                r.block_part(btk, BoltPart);
                api::wrench::on_use(&bolt_id, |host, u| {
                    let cur_r = u.state.get("rotation").unwrap_or("0");
                    let idx = BOLT_ROTS.iter().position(|r| *r == cur_r).unwrap_or(0);
                    let next_r = BOLT_ROTS[(idx + 1) % BOLT_ROTS.len()];
                    set_state(host, u.level, u.pos, &u.state.with("rotation", next_r));
                    play_wrench(host, u.level, u.pos);
                    true
                });
            }
        }
    }

    fn register_sprite_sources(&self, _cx: &RegistrationContext, event: &mut mod_api::RegisterSpriteSourcesEvent<'_>) {
        event.sources.push(SOURCE.into());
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
        let glass = [whole("palettes/ornate_iron_glass"), whole("palettes/ornate_iron_glass_end")].concat();
        add(Joined::Whole, "ornate_iron_glass", glass);

        for s in STONES {
            let with = |side: String| [whole(&stone(s, "cap")), vec![face(&side), face(&format!("{side}_connected"))]].concat();
            add(Joined::Layered, &format!("layered_{s}"), with(stone(s, "layered")));
            add(Joined::Pillar, &format!("{s}_pillar"), with(stone(s, "pillar")));
        }

        let pillar_pair = |top: &str, side: &str| {
            [whole(top), vec![face(side), face(&format!("{side}_connected"))]].concat()
        };
        add(Joined::Pillar, "large_metal_girder", pillar_pair("large_girder_top", "large_girder"));
        for c in DYES {
            add(Joined::Pillar, &format!("{c}_large_metal_girder"), pillar_pair(&format!("large_girders/{c}_top"), &format!("large_girders/{c}")));
            add(Joined::Pillar, &format!("{c}_sheet_metal"), pillar_pair(&format!("sheet_metals/{c}_top"), &format!("sheet_metals/{c}")));
        }
        for m in METALS {
            add(Joined::Pillar, &format!("{m}_sheet_metal"), pillar_pair(&format!("sheet_metals/{m}_top"), &format!("sheet_metals/{m}")));
        }
    }
}

fn register_cog(r: &mut dyn Registrar, name: &str, large: bool) {
    let id = format!("dndecor:{name}");
    let shaftless = format!("dndecor:block/{name}/block_shaftless");
    KineticBlock::new(&id)
        .cog(if large { Cog::Large } else { Cog::Small })
        .part(Part::along_axis("create:block/shaft"))
        .part(Part::along_axis(&shaftless).cog_phase())
        .register(r);
}

fn register_free_spin(r: &mut dyn Registrar, name: &str) {
    let id = format!("dndecor:{name}");
    let model = format!("dndecor:block/{name}/block");
    KineticBlock::new(&id)
        .part(Part::along_axis(&model))
        .register(r);
}

// ───────────────────────── Helpers ─────────────────────────

fn word(on: bool) -> &'static str {
    if on { "true" } else { "false" }
}

fn horiz_from_yaw(yaw: f32) -> Direction {
    let q = ((yaw * 4.0 / 360.0) + 0.5).floor() as i32 & 3;
    match q {
        0 => Direction::South,
        1 => Direction::West,
        2 => Direction::North,
        _ => Direction::East,
    }
}

fn dir_name(d: Direction) -> &'static str {
    match d {
        Direction::North => "north",
        Direction::South => "south",
        Direction::East => "east",
        Direction::West => "west",
        Direction::Up => "up",
        Direction::Down => "down",
    }
}

fn opp_dir(d: Direction) -> Direction {
    match d {
        Direction::North => Direction::South,
        Direction::South => Direction::North,
        Direction::East => Direction::West,
        Direction::West => Direction::East,
        Direction::Up => Direction::Down,
        Direction::Down => Direction::Up,
    }
}

fn axis_of(d: Direction) -> &'static str {
    match d {
        Direction::East | Direction::West => "x",
        Direction::Up | Direction::Down => "y",
        Direction::North | Direction::South => "z",
    }
}

fn set_state(host: &mut dyn ServerHost, level: mod_api::LevelRef, pos: [i32; 3], s: &str) {
    if let Some(st) = host.block_state_id(s) {
        let _ = level.set_block(host, pos, st, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
    }
}

fn play_wrench(host: &mut dyn ServerHost, level: mod_api::LevelRef, pos: [i32; 3]) {
    let at = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
    let pitch = 0.5 + (api::rand() as f32) * 0.5;
    api::play_sound(host, level, "create:wrench_rotate", at, SoundSource::Blocks, 1.0, pitch);
}

fn has_signal_ticks(level: &dyn mod_api::LevelTicksHost, pos: [i32; 3]) -> bool {
    const DIRS: [Direction; 6] = [
        Direction::North, Direction::South, Direction::East,
        Direction::West, Direction::Up, Direction::Down,
    ];
    DIRS.into_iter().any(|d| level.signal(add3(pos, dir_vec(d)), opp_dir(d)) > 0)
}

fn has_signal_write(level: &dyn mod_api::LevelWriteHost, pos: [i32; 3]) -> bool {
    const DIRS: [Direction; 6] = [
        Direction::North, Direction::South, Direction::East,
        Direction::West, Direction::Up, Direction::Down,
    ];
    DIRS.into_iter().any(|d| level.signal(add3(pos, dir_vec(d)), opp_dir(d)) > 0)
}

// ───────────────────────── BlockParts ─────────────────────────

struct BeamPart;

#[mod_api::horizon_part]
impl BlockPart for BeamPart {
    fn state_for_placement(&self, level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let cur = level.state_string(e.state)?;
        let axis = match e.context.face {
            Direction::East | Direction::West => "x",
            Direction::North | Direction::South => "z",
            _ => axis_of(horiz_from_yaw(e.context.yaw)),
        };
        let s = State::new(&cur).with("axis", axis);
        level.block_state_id(&s).map(Some)
    }
}

struct DiagonalGirderPart;

#[mod_api::horizon_part]
impl BlockPart for DiagonalGirderPart {
    fn state_for_placement(&self, level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let cur = level.state_string(e.state)?;
        let pos = [e.context.pos.x, e.context.pos.y, e.context.pos.z];
        let mut dir = horiz_from_yaw(e.context.yaw);
        if e.context.sneaking {
            dir = opp_dir(dir);
        }
        let up = e.context.face == Direction::Down;
        let wl = api::placed_in_water(level, pos);
        let s = State::new(&cur).with("facing", dir_name(dir));
        let s = State::new(&s).with("facing_up", word(up));
        let s = State::new(&s).with("waterlogged", word(wl));
        level.block_state_id(&s).map(Some)
    }
}

struct MetalSupportPart;

#[mod_api::horizon_part]
impl BlockPart for MetalSupportPart {
    fn state_for_placement(&self, level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let cur = level.state_string(e.state)?;
        let id = State::new(&cur).id().to_owned();
        let axis = match horiz_from_yaw(e.context.yaw) {
            Direction::North | Direction::South => "x",
            _ => "z",
        };
        let above = [e.context.pos.x, e.context.pos.y + 1, e.context.pos.z];
        let has_above = level
            .block_state(above)
            .and_then(|s| level.state_string(s))
            .is_some_and(|s| State::new(&s).id() == id);
        let s = State::new(&cur).with("axis", axis);
        let s = State::new(&s).with("top", word(!has_above));
        level.block_state_id(&s).map(Some)
    }

    fn update_shape(&self, level: &mut dyn mod_api::LevelTicksHost, e: &mut mod_api::UpdateShapeEvent) -> Option<BlockState> {
        let cur = level.state_string(e.state)?;
        let st = State::new(&cur);
        let id = st.id().to_owned();
        let above = [e.pos.x, e.pos.y + 1, e.pos.z];
        let has_above = level
            .block_state(above)
            .and_then(|s| level.state_string(s))
            .is_some_and(|s| State::new(&s).id() == id);
        let want = !has_above;
        if st.is("top") != want {
            level.block_state_id(&st.with("top", word(want)))
        } else {
            None
        }
    }
}

struct FacingHorizontalPart {
    opposite: bool,
}

#[mod_api::horizon_part]
impl BlockPart for FacingHorizontalPart {
    fn state_for_placement(&self, level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let cur = level.state_string(e.state)?;
        let mut dir = horiz_from_yaw(e.context.yaw);
        if self.opposite {
            dir = opp_dir(dir);
        }
        level.block_state_id(&State::new(&cur).with("facing", dir_name(dir))).map(Some)
    }
}

struct HorizontalAxisPart;

#[mod_api::horizon_part]
impl BlockPart for HorizontalAxisPart {
    fn state_for_placement(&self, level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let cur = level.state_string(e.state)?;
        let axis = axis_of(horiz_from_yaw(e.context.yaw));
        level.block_state_id(&State::new(&cur).with("axis", axis)).map(Some)
    }
}

struct DisplayBoardPart;

#[mod_api::horizon_part]
impl BlockPart for DisplayBoardPart {
    fn state_for_placement(&self, level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let cur = level.state_string(e.state)?;
        let pos = [e.context.pos.x, e.context.pos.y, e.context.pos.z];
        let dir = opp_dir(horiz_from_yaw(e.context.yaw));
        let wl = api::placed_in_water(level, pos);
        let s = State::new(&cur).with("facing", dir_name(dir));
        let s = State::new(&s).with("waterlogged", word(wl));
        level.block_state_id(&s).map(Some)
    }
}

struct FaceAttachedPart {
    sound: bool,
    extended: bool,
}

#[mod_api::horizon_part]
impl BlockPart for FaceAttachedPart {
    fn state_for_placement(&self, level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let cur = level.state_string(e.state)?;
        let pos = [e.context.pos.x, e.context.pos.y, e.context.pos.z];
        let (face, dir) = match e.context.face {
            Direction::Up => ("floor", horiz_from_yaw(e.context.yaw)),
            Direction::Down => ("ceiling", horiz_from_yaw(e.context.yaw)),
            other => ("wall", other),
        };
        let mut s = State::new(&cur).with("face", face);
        s = State::new(&s).with("facing", dir_name(dir));
        if self.extended {
            s = State::new(&s).with("extended", word(e.context.sneaking));
            s = State::new(&s).with("waterlogged", word(api::placed_in_water(level, pos)));
        }
        level.block_state_id(&s).map(Some)
    }

    fn use_without_item(&self, host: &mut dyn ServerHost, e: &mut mod_api::UseWithoutItemEvent<'_>) -> Option<InteractionResult> {
        if !self.sound {
            return None;
        }
        let level = api::level_of(host, host.dimension())?;
        let at = [e.click.pos[0] as f64 + 0.5, e.click.pos[1] as f64 + 0.5, e.click.pos[2] as f64 + 0.5];
        api::play_sound(host, level, "minecraft:block.lever.click", at, SoundSource::Blocks, 0.3, 0.8);
        Some(InteractionResult::Success)
    }
}

struct LampPart;

#[mod_api::horizon_part]
impl BlockPart for LampPart {
    fn neighbor_changed(&self, level: &mut dyn mod_api::LevelTicksHost, e: &mut mod_api::NeighborChangedEvent) {
        let Some(s) = level.state_string(e.state) else { return };
        let st = State::new(&s);
        let pos = [e.pos.x, e.pos.y, e.pos.z];
        if has_signal_ticks(level, pos) != st.is("powered") {
            let _ = level.schedule_block_tick(pos, e.state.block(), 0);
        }
    }

    fn tick_block(&self, level: &mut dyn mod_api::LevelWriteHost, e: &mut mod_api::TickBlockEvent) -> mod_api::Flow {
        let Some(s) = level.state_string(e.state) else { return mod_api::Flow::Continue };
        let st = State::new(&s);
        let pos = [e.pos.x, e.pos.y, e.pos.z];
        let sig = has_signal_write(level, pos);
        let was = st.is("powered");
        if sig != was {
            let mut next = st.with("powered", word(sig));
            if !was {
                next = State::new(&next).with("lit", word(!st.is("lit")));
            }
            if let Some(b) = level.block_state_id(&next) {
                let _ = level.set_block(pos, b, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
            }
        }
        mod_api::Flow::Cancel
    }
}

struct FrontlightPart;

#[mod_api::horizon_part]
impl BlockPart for FrontlightPart {
    fn state_for_placement(&self, level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let cur = level.state_string(e.state)?;
        let f = e.context.face;
        let additive = if matches!(f, Direction::Up | Direction::Down) { "empty" } else { "top" };
        let mut s = State::new(&cur).with("facing", dir_name(f));
        s = State::new(&s).with("additive", additive);
        s = State::new(&s).with("no_base", word(e.context.sneaking));
        level.block_state_id(&s).map(Some)
    }

    fn neighbor_changed(&self, level: &mut dyn mod_api::LevelTicksHost, e: &mut mod_api::NeighborChangedEvent) {
        let Some(s) = level.state_string(e.state) else { return };
        let st = State::new(&s);
        let pos = [e.pos.x, e.pos.y, e.pos.z];
        if has_signal_ticks(level, pos) != st.is("powered") {
            let _ = level.schedule_block_tick(pos, e.state.block(), 0);
        }
    }

    fn tick_block(&self, level: &mut dyn mod_api::LevelWriteHost, e: &mut mod_api::TickBlockEvent) -> mod_api::Flow {
        let Some(s) = level.state_string(e.state) else { return mod_api::Flow::Continue };
        let st = State::new(&s);
        let pos = [e.pos.x, e.pos.y, e.pos.z];
        let sig = has_signal_write(level, pos);
        let was = st.is("powered");
        if sig != was {
            let mut next = st.with("powered", word(sig));
            if !was {
                next = State::new(&next).with("lit", word(!st.is("lit")));
            }
            if let Some(b) = level.block_state_id(&next) {
                let _ = level.set_block(pos, b, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
            }
        }
        mod_api::Flow::Cancel
    }
}

struct CatwalkPart;

#[mod_api::horizon_part]
impl BlockPart for CatwalkPart {
    fn state_for_placement(&self, level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let cur = level.state_string(e.state)?;
        let pos = [e.context.pos.x, e.context.pos.y, e.context.pos.z];
        let wl = api::placed_in_water(level, pos);
        let layer = match e.context.face {
            Direction::Down => 8,
            Direction::Up => 1,
            other => {
                let adj = add3(pos, dir_vec(opp_dir(other)));
                level
                    .block_state(adj)
                    .and_then(|s| level.state_string(s))
                    .and_then(|s| State::new(&s).get("layer").and_then(|l| l.parse::<i32>().ok()))
                    .unwrap_or(8)
            }
        };
        let s = State::new(&cur).with("layer", &layer.to_string());
        let s = State::new(&s).with("waterlogged", word(wl));
        level.block_state_id(&s).map(Some)
    }
}

struct BoilerPart;

#[mod_api::horizon_part]
impl BlockPart for BoilerPart {
    fn state_for_placement(&self, level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let cur = level.state_string(e.state)?;
        let axis = axis_of(e.context.face);
        level.block_state_id(&State::new(&cur).with("axis", axis)).map(Some)
    }
}

struct BoltPart;

#[mod_api::horizon_part]
impl BlockPart for BoltPart {
    fn state_for_placement(&self, level: &dyn mod_api::LevelHost, e: &mut mod_api::StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let cur = level.state_string(e.state)?;
        let pos = [e.context.pos.x, e.context.pos.y, e.context.pos.z];
        let wl = api::placed_in_water(level, pos);
        let s = State::new(&cur).with("facing", dir_name(e.context.face));
        let s = State::new(&s).with("waterlogged", word(wl));
        level.block_state_id(&s).map(Some)
    }
}

struct VelvetPart;

#[mod_api::horizon_part]
impl BlockPart for VelvetPart {
    fn use_item_on(&self, host: &mut dyn ServerHost, e: &mut mod_api::UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let item_id = e.click.stack?.item().id(&*host);
        let color = item_id.strip_prefix("minecraft:")?.strip_suffix("_dye")?;
        if !DYES.contains(&color) {
            return None;
        }
        let target = format!("dndecor:{color}_velvet_block");
        let cur = host.block_state_string(e.state)?;
        if State::new(&cur).id() == target {
            return None;
        }
        let level = api::level_of(host, host.dimension())?;
        set_state(host, level, e.click.pos, &target);
        let at = [e.click.pos[0] as f64 + 0.5, e.click.pos[1] as f64 + 0.5, e.click.pos[2] as f64 + 0.5];
        api::play_sound(host, level, "minecraft:item.dye.use", at, SoundSource::Blocks, 1.0, 1.0);
        Some(InteractionResult::Success)
    }
}

// ───────────────────────── Connected Textures ─────────────────────────

fn plain() -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = [
        "zinc_checker_tiles",
        "dark_metal_plating",
        "stone_metal",
        "small_deepslate_tiles",
        "ornate_grate",
    ]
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
    all.extend([
        "industrial_plating_block".to_owned(),
        "industrial_plating_block_side".to_owned(),
        "palettes/ornate_iron_glass".to_owned(),
        "palettes/ornate_iron_glass_end".to_owned(),
        "large_girder_top".to_owned(),
    ]);
    all.extend(STONES.map(|s| stone(s, "cap")));
    for c in DYES {
        all.push(format!("large_girders/{c}_top"));
        all.push(format!("sheet_metals/{c}_top"));
    }
    for m in METALS {
        all.push(format!("sheet_metals/{m}_top"));
    }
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
