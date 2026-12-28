"""Create: Design n' Decor (BBB: DrMangoTea, LopyLuna, Pepa; code and data MIT, pictures, models and texts All Rights
Reserved): standalone Horizon port importer. Generates all Horizon block/item definitions, loot tables, tags,
recipes, creative tab, and thin item-model pointers. Zero ARR assets are copied; textures, models, blockstates,
and lang come from the official mod jar via [[jar]] in horizon-mod.toml.
The 16 Dye Depot extra dye colours are omitted (they require Dye Depot).

    python tools/import_design_n_decor.py <Create-Design-n-Decor source>
"""
import json
import pathlib
import re
import shutil
import sys

SRC_ROOT = pathlib.Path(sys.argv[1])
SRC = SRC_ROOT / "src/generated/resources/data"
SRC_ASSETS = SRC_ROOT / "src/generated/resources/assets"
ROOT = pathlib.Path(__file__).resolve().parent.parent
NS = "dndecor"

# `DyeColor.getMapColor`
DYES = {
    "white": 8, "orange": 15, "magenta": 16, "light_blue": 17,
    "yellow": 18, "lime": 19, "pink": 20, "gray": 21,
    "light_gray": 22, "cyan": 23, "purple": 24, "blue": 25,
    "brown": 26, "green": 27, "red": 28, "black": 29,
}

# `AllMetalTypes` (8 active metals, no external mod deps)
METALS = {
    "brass":      (40, "gold_block"),
    "andesite":   (11, "stone"),
    "zinc":       (61, "gold_block"),
    "copper":     (15, "copper_block"),
    "industrial": (21, "netherite_block"),
    "gold":       (18, "gold_block"),
    "iron":       (8,  "gold_block"),
    "netherite":  (21, "netherite_block"),
}


def look(color, hardness, resistance, sounds, tool=True, **extra):
    d = {
        "map_color": color,
        "hardness": hardness,
        "explosion_resistance": resistance,
        "sounds": f"minecraft:{sounds}",
        "requires_tool": tool,
    }
    if extra.pop("no_occlusion", False):
        d["occludes"] = False
    d.update(extra)
    return d


# `DnDecorStoneTypes` (9 stones with full cut/brick/pillar sets)
STONES = {
    "stone": look(11, 1.5, 6.0, "stone"),
    "packed_mud": look(44, 1.0, 3.0, "packed_mud", False),
    "amethyst": look(24, 1.5, 1.5, "amethyst_block"),
    "netherrack": look(35, 0.4, 0.4, "netherrack"),
    "basalt": look(29, 1.25, 4.2, "basalt"),
    "blackstone": look(29, 1.5, 6.0, "stone"),
    "weathered_limestone": look(22, 0.8, 0.8, "stone"),
    "gabbro": look(44, 1.25, 6.0, "polished_deepslate"),
    "dolomite": look(36, 1.25, 6.0, "tuff"),
}
OWN_STONES = ["weathered_limestone", "gabbro", "dolomite"]

# All 22 stone types for millstones and crushing wheels (excluding andesite which is base Create)
ALL_MILL_STONES = {
    **STONES,
    "granite": look(10, 1.5, 6.0, "stone"),
    "diorite": look(14, 1.5, 6.0, "stone"),
    "calcite": look(36, 0.75, 0.75, "calcite"),
    "dripstone": look(48, 1.5, 1.0, "dripstone_block"),
    "deepslate": look(59, 3.0, 6.0, "deepslate"),
    "tuff": look(43, 1.5, 6.0, "tuff"),
    "limestone": look(2, 1.25, 6.0, "stone"),
    "scoria": look(26, 1.25, 6.0, "stone"),
    "scorchia": look(29, 1.25, 6.0, "stone"),
    "asurine": look(25, 1.25, 6.0, "stone"),
    "crimsite": look(28, 1.25, 6.0, "stone"),
    "ochrum": look(18, 1.25, 6.0, "stone"),
    "veridium": look(23, 1.25, 6.0, "stone"),
}

SIDES = {side: {"type": "boolean"} for side in ("north", "south", "east", "west")}
AXIS_XYZ = {"axis": {"type": "enum", "values": ["x", "y", "z"]}}
AXIS_XZ = {"axis": {"type": "enum", "values": ["x", "z"]}}
FACING_6 = {"facing": {"type": "enum", "values": ["north", "east", "south", "west", "up", "down"]}}
FACING_4 = {"facing": {"type": "enum", "values": ["north", "east", "south", "west"]}}
WATERLOGGED = {"waterlogged": {"type": "boolean"}}

BLOCKS = {}
NO_ITEM_BLOCKS = set()
ITEMS = {}


def block(name, properties, shape=None, *, state_properties=None, default_state=None, has_item=True, template_override=None, state_light=None):
    tpl = template_override or {
        None: "minecraft:stone",
        "slab": "minecraft:stone_slab",
        "stairs": "minecraft:stone_stairs",
        "wall": "minecraft:cobblestone_wall",
        "pillar": "minecraft:quartz_pillar",
        "glass": "minecraft:glass",
        "pane": "minecraft:glass_pane",
        "wool": "minecraft:white_wool",
        "chain": "minecraft:chain",
        "lever": "minecraft:lever",
    }[shape]
    j = {"template": tpl, "properties": properties}
    sp = dict(state_properties or {})
    ds = dict(default_state or {})
    if shape == "pillar":
        sp = {**SIDES, **sp}
        ds = {**{side: "false" for side in SIDES}, **ds}
    if sp:
        j["state_properties"] = sp
    if ds:
        j["default_state"] = ds
    if state_light:
        j["state_light"] = state_light
    BLOCKS[name] = j
    if not has_item:
        NO_ITEM_BLOCKS.add(name)


# ─── 1. Industrial / Dark Metal / Zinc / Stone Metal / Deepslate Tiles ───
DARK = look(29, 0.5, 1.5, "netherite_block", False)
SOFT_METAL = look(21, 3.0, 6.0, "netherite_block")
block("industrial_plating_block", look(21, 3.0, 6.0, "netherite_block"))
block("zinc_bricks", look(61, 3.0, 6.0, "gold_block"))
block("zinc_checker_tiles", look(61, 3.0, 6.0, "gold_block"))
block("dark_metal_block", DARK)
block("dark_metal_plating", DARK)
block("dark_metal_block_slab", DARK, "slab")
block("dark_metal_block_stairs", DARK, "stairs")
block("dark_metal_bricks", DARK)
block("dark_metal_brick_slab", DARK, "slab")
block("dark_metal_brick_stairs", DARK, "stairs")
block("stone_metal", look(45, 1.5, 2.0, "polished_deepslate", False))
block("small_deepslate_tiles", look(59, 1.5, 6.0, "polished_deepslate"))

for color, of in DYES.items():
    block(f"{color}_dark_metal_block", DARK | {"map_color": of})
    block(f"{color}_dark_metal_plating", DARK | {"map_color": of})
    block(f"{color}_stone_metal", look(of, 1.5, 2.0, "polished_deepslate", False))
    block(f"{color}_small_deepslate_tiles", look(of, 1.5, 6.0, "polished_deepslate"))

# ─── 2. Velvet Blocks (16 dyes) ───
for color, of in DYES.items():
    block(f"{color}_velvet_block", look(of, 0.8, 0.8, "white_wool", False), "wool")

# ─── 3. Ornate Grate & Ornate Iron Glass / Pane ───
block("ornate_grate", look(43, 2.0, 3.0, "oak_planks", False, no_occlusion=True), "glass")
block("ornate_iron_glass", look(44, 0.3, 0.3, "glass", False, no_occlusion=True), "glass")
block("ornate_iron_glass_pane", look(44, 0.3, 0.3, "glass", False, no_occlusion=True), "pane")

# ─── 4. Stone Palette Types (9 stones) ───
for stone, p in STONES.items():
    if stone in OWN_STONES:
        block(stone, p)
    for whole, part in (
        (f"cut_{stone}", f"cut_{stone}"),
        (f"polished_cut_{stone}", f"polished_cut_{stone}"),
        (f"cut_{stone}_bricks", f"cut_{stone}_brick"),
        (f"small_{stone}_bricks", f"small_{stone}_brick"),
    ):
        block(whole, p)
        for shape in ("slab", "stairs", "wall"):
            block(f"{part}_{shape}", p, shape)
    block(f"layered_{stone}", p)
    block(f"{stone}_pillar", p, "pillar")

# ─── 5. Large Metal Girders & Sheet Metals (Connected Pillars) ───
block("large_metal_girder", SOFT_METAL, "pillar")
for color, of in DYES.items():
    block(f"{color}_large_metal_girder", look(of, 3.0, 6.0, "netherite_block"), "pillar")
    block(f"{color}_sheet_metal", look(of, 3.0, 6.0, "netherite_block"), "pillar")
for m, (mc, snd) in METALS.items():
    block(f"{m}_sheet_metal", look(mc, 3.0, 6.0, snd), "pillar")

# ─── 6. Structural Metalwork: Beam, Diagonal Girder, Metal Supports ───
block("beam", look(21, 3.0, 6.0, "netherite_block", no_occlusion=True),
      state_properties={**AXIS_XZ, "beam": {"type": "enum", "values": ["top", "bottom", "both"]}},
      default_state={"axis": "x", "beam": "both"})
block("diagonal_girder", look(21, 3.0, 6.0, "netherite_block", False, no_occlusion=True),
      state_properties={**FACING_6, "facing_up": {"type": "boolean"}, **WATERLOGGED},
      default_state={"facing": "north", "facing_up": "false", "waterlogged": "false"})
block("metal_support", look(21, 3.0, 6.0, "netherite_block", no_occlusion=True),
      state_properties={**AXIS_XZ, "top": {"type": "boolean"}},
      default_state={"axis": "x", "top": "true"})
block("diagonal_metal_support", look(21, 3.0, 6.0, "netherite_block", no_occlusion=True),
      state_properties=FACING_4,
      default_state={"facing": "north"})

# ─── 7. Containers (base + 16 dyed + 16 solid dyed) ───
CONTAINER_SP = {**AXIS_XZ, "large": {"type": "boolean"}}
CONTAINER_DS = {"axis": "x", "large": "false"}
block("container", look(47, 3.0, 1200.0, "netherite_block"), state_properties=CONTAINER_SP, default_state=CONTAINER_DS)
for color, of in DYES.items():
    block(f"{color}_container", look(of, 3.0, 1200.0, "netherite_block"), state_properties=CONTAINER_SP, default_state=CONTAINER_DS)
    block(f"solid_{color}_container", look(of, 3.0, 1200.0, "netherite_block"), state_properties=CONTAINER_SP, default_state=CONTAINER_DS)

# ─── 8. Metal Floors (7 metals + 8 copper variants) ───
for m, (mc, snd) in METALS.items():
    if m == "copper":
        for prefix, cmc in (
            ("", 15), ("exposed_", 44), ("weathered_", 56), ("oxidized_", 55),
            ("waxed_", 15), ("waxed_exposed_", 44), ("waxed_weathered_", 56), ("waxed_oxidized_", 55),
        ):
            block(f"{prefix}copper_floor", look(cmc, 3.0, 6.0, "copper_block"))
    else:
        block(f"{m}_floor", look(mc, 3.0, 6.0, snd))

# ─── 9. Catwalks, Large Chains, Bolts, Frontlights, Lamps, Boilers (8 metals) ───
BOLT_ROT = {"type": "enum", "values": ["0", "45", "90", "135", "180", "225", "270", "315"]}
FRONTLIGHT_ADD = {"type": "enum", "values": ["empty", "top", "grate"]}
BOILER_SIZE = {"type": "enum", "values": ["small", "normal", "medium", "large"]}

block("boiler_structure", look(21, 3.0, 6.0, "netherite_block", no_occlusion=True),
      state_properties={"size": BOILER_SIZE}, default_state={"size": "small"}, has_item=False)

for m, (mc, snd) in METALS.items():
    block(f"{m}_catwalk", look(mc, 3.0, 6.0, "copper_grate", no_occlusion=True),
          state_properties={"layer": {"type": "int", "min": 1, "max": 8}, **WATERLOGGED},
          default_state={"layer": "8", "waterlogged": "false"})
    block(f"large_{m}_chain", look(mc, 3.0, 6.0, "chain", no_occlusion=True), "chain")
    for btype in ("cross", "dash", "dot", "flat"):
        block(f"{m}_{btype}_bolt", look(mc, 3.0, 6.0, "netherite_block", no_occlusion=True),
              state_properties={**FACING_6, "rotation": BOLT_ROT, **WATERLOGGED},
              default_state={"facing": "up", "rotation": "0", "waterlogged": "false"})
    fl_snd = "netherite_block" if m == "brass" else "copper_bulb"
    lit_light = {"properties": ["lit"], "values": {"true": 15, "false": 0}}
    block(f"{m}_frontlight", look(mc, 3.0, 6.0, fl_snd, no_occlusion=True),
          state_properties={
              **FACING_6,
              "lit": {"type": "boolean"},
              "powered": {"type": "boolean"},
              "additive": FRONTLIGHT_ADD,
              "rotated": {"type": "boolean"},
              "no_base": {"type": "boolean"},
          },
          default_state={"facing": "north", "lit": "false", "powered": "false", "additive": "top", "rotated": "false", "no_base": "false"},
          state_light=lit_light)
    block(f"{m}_lamp", look(mc, 3.0, 6.0, "copper_bulb"),
          state_properties={"lit": {"type": "boolean"}, "powered": {"type": "boolean"}},
          default_state={"lit": "false", "powered": "false"},
          state_light=lit_light)
    block(f"{m}_boiler", look(mc, 3.0, 6.0, snd, no_occlusion=True),
          state_properties={**AXIS_XYZ, "size": BOILER_SIZE},
          default_state={"axis": "z", "size": "small"})

# ─── 10. Redstone & Decor Interactables: Breaker Switch, Stepped Lever, Text Plate ───
ATTACH_FACE = {"face": {"type": "enum", "values": ["floor", "wall", "ceiling"]}}
block("breaker_switch", look(21, 0.5, 0.5, "stone", False, no_occlusion=True),
      state_properties={**ATTACH_FACE, **FACING_4}, default_state={"face": "wall", "facing": "north"})
block("stepped_lever", look(40, 0.5, 0.5, "stone", False, no_occlusion=True),
      state_properties={**ATTACH_FACE, **FACING_4}, default_state={"face": "wall", "facing": "north"})
block("text_plate", look(21, 0.5, 0.5, "netherite_block", False, no_occlusion=True),
      state_properties={**ATTACH_FACE, **FACING_4, "extended": {"type": "boolean"}, **WATERLOGGED},
      default_state={"face": "floor", "facing": "north", "extended": "false", "waterlogged": "false"})

# ─── 11. Full Belt & Belt Connector Item ───
block("belt", look(21, 0.8, 0.8, "white_wool", False, no_occlusion=True),
      state_properties={
          "casing": {"type": "boolean"},
          **FACING_4,
          "part": {"type": "enum", "values": ["start", "middle", "end", "pulley"]},
          "slope": {"type": "enum", "values": ["horizontal", "upward", "downward", "vertical", "sideways"]},
          **WATERLOGGED,
      },
      default_state={"casing": "false", "facing": "north", "part": "middle", "slope": "horizontal", "waterlogged": "false"},
      has_item=False)
ITEMS["belt_connector"] = {"properties": {"max_stack_size": 64}}

# ─── 12. Dyed Display Boards, Dyed Flywheels, Large Fans ───
for color, of in DYES.items():
    block(f"{color}_display_board", look(of, 3.0, 6.0, "netherite_block", no_occlusion=True),
          state_properties={**FACING_4, "up": {"type": "boolean"}, "down": {"type": "boolean"}, **WATERLOGGED},
          default_state={"facing": "north", "up": "false", "down": "false", "waterlogged": "false"})
    block(f"{color}_flywheel", look(of, 3.0, 6.0, "netherite_block", False, no_occlusion=True),
          state_properties=AXIS_XYZ, default_state={"axis": "y"})

block("large_fan", look(22, 3.0, 6.0, "netherite_block", False, no_occlusion=True),
      state_properties=AXIS_XYZ, default_state={"axis": "y"})
for color, of in DYES.items():
    block(f"{color}_large_fan", look(of, 3.0, 6.0, "netherite_block", False, no_occlusion=True),
          state_properties=AXIS_XYZ, default_state={"axis": "y"})

# ─── 13. Cogwheels (Dark Metal, Industrial, + 16 dyed variants of all 4) ───
for name, mc in (
    ("dark_metal_cogwheel", 29),
    ("large_dark_metal_cogwheel", 29),
    ("industrial_cogwheel", 21),
    ("large_industrial_cogwheel", 21),
):
    block(name, look(mc, 3.0, 6.0, "netherite_block", False, no_occlusion=True),
          state_properties=AXIS_XYZ, default_state={"axis": "y"})
for color, of in DYES.items():
    for suffix in ("cogwheel", "large_cogwheel", "industrial_cogwheel", "large_industrial_cogwheel"):
        block(f"{color}_{suffix}", look(of, 3.0, 6.0, "netherite_block", False, no_occlusion=True),
              state_properties=AXIS_XYZ, default_state={"axis": "y"})

# ─── 14. Stone-Type Millstones & Crushing Wheels (22 stones each) ───
for stone, p in ALL_MILL_STONES.items():
    block(f"{stone}_millstone", p | {"no_occlusion": True})
    block(f"{stone}_crushing_wheel", p | {"no_occlusion": True},
          state_properties=AXIS_XYZ, default_state={"axis": "y"})


def loot_now(v):
    if isinstance(v, list):
        return [loot_now(x) for x in v]
    if not isinstance(v, dict):
        return v
    v = dict(v)
    if isinstance(v.get("condition"), str) and "type" not in v:
        v = {"type": v.pop("condition"), **v}
        if v["type"] == "minecraft:block_state_property":
            v = {"type": "minecraft:match_block", "blocks": v["block"], "state": v["properties"]}
    if isinstance(v.get("function"), str) and "type" not in v:
        v = {"type": v.pop("function"), **v}
    if "conditions" in v:
        c = v.pop("conditions")
        v["condition"] = c[0] if len(c) == 1 else {"type": "minecraft:all_of", "terms": c}
    if "functions" in v:
        f = v.pop("functions")
        v["modifier"] = f[0] if len(f) == 1 else f
    return {k: loot_now(x) for k, x in v.items()}


def ingredient(v):
    if isinstance(v, list):
        return [ingredient(i) for i in v]
    if isinstance(v, dict) and len(v) == 1:
        return v["item"] if "item" in v else "#" + v["tag"]
    return v


def recipe(v):
    v = dict(v)
    v.pop("neoforge:conditions", None)
    for key in ("ingredient", "ingredients"):
        if key in v:
            v[key] = ingredient(v[key])
    if "key" in v:
        v["key"] = {k: ingredient(i) for k, i in v["key"].items()}
    return v


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def put(path, value):
    path = ROOT / path
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")


for folder in ("data", f"assets/{NS}"):
    shutil.rmtree(ROOT / folder, ignore_errors=True)

# Atlas source for connected textures (code-driven sprite slicing, zero copied ARR art)
put(f"assets/{NS}/atlases/blocks.json", {"sources": [{"type": f"{NS}:sheets"}]})

ALL_OWN_ITEMS = (set(BLOCKS.keys()) - NO_ITEM_BLOCKS) | set(ITEMS.keys())

for name, j in BLOCKS.items():
    put(f"data/{NS}/horizon/block/{name}.json", j)
    lt = SRC / f"{NS}/loot_table/blocks/{name}.json"
    if lt.exists():
        put(f"data/{NS}/loot_table/blocks/{name}.json", loot_now(load(lt)))
    if name not in NO_ITEM_BLOCKS:
        put(f"assets/{NS}/items/{name}.json", {"model": {"type": "minecraft:model", "model": f"{NS}:item/{name}"}})
        if name.startswith("netherite_") or name.startswith("large_netherite_"):
            put(f"data/{NS}/horizon/item/{name}.json", {"block": f"{NS}:{name}", "properties": {"fire_resistant": True}})

for name, j in ITEMS.items():
    put(f"data/{NS}/horizon/item/{name}.json", j)
    put(f"assets/{NS}/items/{name}.json", {"model": {"type": "minecraft:model", "model": f"{NS}:item/{name}"}})

# Tags: keep all entries that exist in our ported blocks/items or vanilla/create/c
tags = {}
for file in SRC.glob("*/tags/**/*.json"):
    ns, _, kind, *rest = file.relative_to(SRC).with_suffix("").parts
    tags[ns, kind, "/".join(rest)] = [v if isinstance(v, str) else v["id"] for v in load(file)["values"]]


def kept(v, kind, seen=()):
    if not v.startswith("#"):
        if not v.startswith(NS + ":"):
            return True
        name = v.split(":", 1)[1]
        return name in (BLOCKS if kind == "block" else ALL_OWN_ITEMS)
    ns, name = v[1:].split(":", 1)
    inner = tags.get((ns, kind, name))
    return inner is not None and v not in seen and any(kept(i, kind, (*seen, v)) for i in inner)


for (ns, kind, name), values in tags.items():
    if kind not in ("block", "item"):
        continue
    values = [v for v in values if kept(v, kind) and (ns == NS or v.lstrip("#").startswith(NS + ":"))]
    if values:
        put(f"data/{ns}/tags/{kind}/{name}.json", {"values": values})

# Recipes & recipe advancements (filter out Dye Depot conditional recipes and any unported mod deps)
own_tags = {
    (ns, name)
    for (ns, kind, name), values in tags.items()
    if kind == "item" and (ns == NS or all(v.lstrip("#").startswith(NS + ":") for v in values))
}
count = 0
for file in sorted((SRC / NS / "recipe").rglob("*.json")):
    j = load(file)
    if "neoforge:conditions" in j:
        continue
    raw = json.dumps(j)
    items = set(re.findall(rf'"(?:item|id)": "{NS}:([a-z0-9_/]+)"', raw))
    needs = set(re.findall(r'"tag": "([a-z0-9_/]+:[a-z0-9_/]+)"', raw))
    if not items <= ALL_OWN_ITEMS:
        continue
    if not all(kept(f"#{t}", "item") for t in needs if tuple(t.split(":", 1)) in own_tags):
        continue
    name = file.relative_to(SRC / NS / "recipe").as_posix()
    put(f"data/{NS}/recipe/{name}", recipe(j))
    count += 1
    for known in (SRC / NS / "advancement/recipes").glob(f"*/{name}"):
        adv = load(known)
        adv.pop("neoforge:conditions", None)
        put(f"data/{NS}/advancement/recipes/{known.relative_to(SRC / NS / 'advancement/recipes').as_posix()}", adv)

# Creative tab under dndecor namespace
tab_items = [f"{NS}:{n}" for n in BLOCKS if n not in NO_ITEM_BLOCKS] + [f"{NS}:{n}" for n in ITEMS]
put(f"data/{NS}/horizon/creative_tab/{NS}.json", {
    "title": "Create: Design n' Decor",
    "icon": f"{NS}:dark_metal_plating",
    "items": tab_items,
})

shutil.copyfile(SRC_ROOT / "LICENSE", ROOT / "LICENSE-design-n-decor.txt")
print(f"Generated {len(BLOCKS)} blocks, {len(ITEMS)} items, {count} recipes ({len(tab_items)} creative tab entries)")
