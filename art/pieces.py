"""Models the chess set and renders it. Run with Blender, from the repository root:

    blender --background --factory-startup --python art/pieces.py -- docs/pieces

Every piece but the knight is a profile turned on a lathe, like the wooden ones.
"""
import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector

OUT = Path(sys.argv[sys.argv.index("--") + 1]).resolve()
OUT.mkdir(parents=True, exist_ok=True)

BASE = [(0, 0), (.40, 0), (.42, .03), (.42, .09), (.38, .13), (.36, .15), (.37, .18), (.33, .23)]
# Radius and height, from the foot up.
PROFILES = {
    "p": BASE + [(.20, .32), (.145, .48), (.13, .58), (.21, .62), (.21, .655), (.13, .68), (.18, .73), (.215, .82), (.20, .92), (.13, 1.0), (0, 1.03)],
    "r": BASE + [(.27, .30), (.235, .45), (.225, .70), (.25, .78), (.32, .82), (.33, .86), (.33, 1.08), (.235, 1.08), (.235, .98), (0, .98)],
    "b": BASE + [(.22, .33), (.155, .52), (.14, .74), (.23, .78), (.23, .815), (.15, .84), (.17, .90), (.215, 1.0), (.20, 1.12), (.12, 1.25), (.055, 1.31), (.08, 1.35), (.075, 1.40), (0, 1.43)],
    "q": BASE + [(.24, .33), (.17, .55), (.15, .90), (.25, .95), (.25, .985), (.17, 1.01), (.19, 1.12), (.29, 1.34), (.25, 1.36), (.21, 1.31), (.12, 1.38), (.06, 1.41), (.075, 1.45), (.06, 1.50), (0, 1.52)],
    "k": BASE + [(.25, .33), (.18, .55), (.165, .94), (.26, .99), (.26, 1.03), (.18, 1.05), (.20, 1.16), (.27, 1.38), (.25, 1.41), (.13, 1.47), (.05, 1.49), (0, 1.49)],
    "n": BASE + [(.29, .27), (.27, .31), (0, .31)],
}
# The knight's head from the side, facing left.
HEAD = [(-.20, .28), (.24, .28), (.27, .50), (.25, .78), (.17, .98), (.06, 1.12), (.02, 1.24), (-.05, 1.12), (-.14, 1.04), (-.25, .90), (-.36, .78), (-.37, .69), (-.30, .64), (-.20, .69), (-.10, .70), (-.16, .56), (-.21, .42)]


def flowing(points):
    """A smooth curve through the points, keeping the sharp corners sharp."""
    points = [Vector(p) for p in points]
    sharp = [True]
    for a, b, c in zip(points, points[1:], points[2:]):
        sharp.append((b - a).angle(c - b) > math.radians(62))
    sharp.append(True)
    out = [points[0]]
    for i, (a, b) in enumerate(zip(points, points[1:])):
        length = (b - a).length
        lean = lambda j: (points[j + 1] - points[j - 1]).normalized() * length
        ta = (b - a) if sharp[i] else lean(i)
        tb = (b - a) if sharp[i + 1] else lean(i + 1)
        for k in range(1, 7):
            t = k / 6
            q = a * (2 * t**3 - 3 * t**2 + 1) + ta * (t**3 - 2 * t**2 + t) + b * (3 * t**2 - 2 * t**3) + tb * (t**3 - t**2)
            out.append(Vector((max(q.x, 0), q.y)))
    out[-1].x = points[-1].x
    return [(0 if q.x < 1e-5 else q.x, q.y) for q in out]


def turned(profile, name):
    profile = flowing(profile)
    mesh = bpy.data.meshes.new(name)
    b = bmesh.new()
    steps = 72
    rings = []
    for r, z in profile:
        if r == 0:
            rings.append([b.verts.new((0, 0, z))])
        else:
            rings.append([b.verts.new((r * math.cos(a), r * math.sin(a), z)) for a in (2 * math.pi * i / steps for i in range(steps))])
    for low, high in zip(rings, rings[1:]):
        for i in range(steps):
            j = (i + 1) % steps
            quad = [low[i % len(low)], low[j % len(low)], high[j % len(high)], high[i % len(high)]]
            b.faces.new(list(dict.fromkeys(quad)))
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    b.to_mesh(mesh)
    b.free()
    o = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(o)
    mesh.shade_smooth()
    bevel = o.modifiers.new("soft edges", "BEVEL")
    bevel.width, bevel.segments, bevel.angle_limit = .012, 3, math.radians(28)
    return o


def solid(outline, name, width):
    """A flat outline given thickness, thinner towards the top."""
    b = bmesh.new()
    sides = []
    for sign in (-1, 1):
        sides.append([b.verts.new((x, sign * width * (1 - .45 * max(0, z - .45)), z)) for x, z in outline])
    b.faces.new(sides[0])
    b.faces.new(sides[1][::-1])
    n = len(outline)
    for i in range(n):
        b.faces.new([sides[0][i], sides[1][i], sides[1][(i + 1) % n], sides[0][(i + 1) % n]])
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    mesh = bpy.data.meshes.new(name)
    b.to_mesh(mesh)
    b.free()
    o = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(o)
    bevel = o.modifiers.new("carved", "BEVEL")
    bevel.width, bevel.segments, bevel.limit_method = .07, 5, "ANGLE"
    mesh.shade_smooth()
    return o


def box(size, at, name, turn=0):
    bpy.ops.mesh.primitive_cube_add(size=1, location=at, rotation=(0, turn, 0))
    o = bpy.context.object
    o.name, o.scale = name, size
    bpy.ops.object.transform_apply(location=False, rotation=False)
    bevel = o.modifiers.new("soft edges", "BEVEL")
    bevel.width, bevel.segments = .014, 3
    return o


def cut(o, tools):
    for t in tools:
        t.modifiers.clear()
        m = o.modifiers.new("cut", "BOOLEAN")
        m.operation, m.object = "DIFFERENCE", t
        # Cuts come before the softened edges.
        o.modifiers.move(len(o.modifiers) - 1, 0)
        t.hide_render = True
        t["tool"] = True


def ball(r, at, name):
    bpy.ops.mesh.primitive_uv_sphere_add(radius=r, location=at, segments=32, ring_count=16)
    o = bpy.context.object
    o.name = name
    o.data.shade_smooth()
    return o


def build(kind):
    body = turned(PROFILES[kind], f"{kind} body")
    parts = [body]
    if kind == "r":
        cut(body, [box((.9, .12, .2), (0, 0, 1.10), f"r notch {i}", 0) for i in range(3)])
        for i, m in enumerate([o for o in bpy.data.objects if o.name.startswith("r notch")]):
            m.rotation_euler.z = math.pi / 3 * i + math.pi / 6
    if kind == "b":
        cut(body, [box((.36, .6, .035), (.17, 0, 1.13), "b slit", math.radians(-52))])
    if kind == "q":
        parts += [ball(.042, (.275 * math.cos(a), .275 * math.sin(a), 1.365), "q pearl") for a in (2 * math.pi * i / 9 for i in range(9))]
    if kind == "k":
        parts += [box((.07, .07, .26), (0, 0, 1.60), "k post"), box((.23, .085, .075), (0, 0, 1.63), "k bar")]
    if kind == "n":
        head = solid(HEAD, "n head", .155)
        parts += [head, ball(.03, (-.17, -.118, .90), "n eye"), ball(.03, (-.17, .118, .90), "n eye")]
    return parts


def lacquer(name, colour, rough):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    s = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    s.inputs["Base Color"].default_value = (*colour, 1)
    s.inputs["Roughness"].default_value = rough
    s.inputs["Coat Weight"].default_value = .35
    s.inputs["Coat Roughness"].default_value = .15
    return m


bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.cycles.samples = 96
scene.cycles.use_denoising = True
scene.render.film_transparent = True
scene.render.resolution_x = scene.render.resolution_y = 256
scene.render.image_settings.file_format = "PNG"
scene.render.image_settings.color_mode = "RGBA"
scene.view_settings.view_transform = "Standard"
scene.world = bpy.data.worlds.new("room")
scene.world.use_nodes = True
back = next(n for n in scene.world.node_tree.nodes if n.type == "BACKGROUND")
back.inputs[0].default_value = (1, .97, .93, 1)
back.inputs[1].default_value = .42


def lamp(at, power, size):
    d = bpy.data.lights.new("lamp", "AREA")
    d.energy, d.size = power, size
    o = bpy.data.objects.new("lamp", d)
    scene.collection.objects.link(o)
    o.location = at
    o.rotation_euler = (Vector((0, 0, .7)) - Vector(at)).to_track_quat("-Z", "Y").to_euler()


lamp((-2.5, -3, 4), 120, 1.4)
lamp((3, -1.5, 2), 22, 2)
lamp((1.5, 3, 3.5), 130, 1.2)

cam = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
scene.collection.objects.link(cam)
scene.camera = cam
cam.data.type = "ORTHO"
cam.data.ortho_scale = 1.86
tilt = math.radians(24)
cam.location = (0, -6 * math.cos(tilt), .74 + 6 * math.sin(tilt))
cam.rotation_euler = (math.pi / 2 - tilt, 0, 0)

ivory = lacquer("ivory", (.84, .70, .50), .32)
ebony = lacquer("ebony", (.028, .020, .018), .30)
sets = {k: build(k) for k in PROFILES}
# A little squat, so that they read well in a small square.
for o in bpy.data.objects:
    if o.type == "MESH":
        o.matrix_world = Matrix.Diagonal((1.12, 1.12, .92, 1)) @ o.matrix_world
for k, parts in sets.items():
    for other, os in sets.items():
        for o in os:
            o.hide_render = other != k
    for side, paint in (("w", ivory), ("b", ebony)):
        for o in parts:
            o.data.materials.clear()
            o.data.materials.append(paint)
        scene.render.filepath = str(OUT / f"{side}{k}.png")
        bpy.ops.render.render(write_still=True)

# The set as a model, one piece beside the next, for anyone to print or reuse.
for i, (k, parts) in enumerate(sets.items()):
    for o in parts:
        o.hide_render = False
        o.location.x += i
        o.data.materials.clear()
        o.data.materials.append(ivory)
for o in bpy.data.objects:
    o.select_set(o.type == "MESH" and "tool" not in o)
bpy.ops.export_scene.gltf(filepath=str(Path(__file__).resolve().parent / "pieces.glb"), use_selection=True, export_apply=True)
