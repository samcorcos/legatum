"""Run with blender -b --factory-startup --python-exit-code 1 -P build.py -- OUT MODEL..."""

import sys
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import motor


def build(name, out):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if name not in ("semi", "lorry", "packhorse", "wagon"):
        raise ValueError(f"Unknown caravan model {name}")
    if name in ("semi", "lorry"):
        getattr(motor, name)()
    else:
        import horse

        horse.build(name == "wagon")
    scene = bpy.context.scene
    # Welding split corners from the mounted unit can leave coincident faces.
    for obj in scene.objects:
        if obj.type == "MESH":
            obj.data.validate()
            # Bake once so the glTF exporter shares paint across modified and plain parts.
            if obj.modifiers:
                bpy.context.view_layer.objects.active = obj
                for modifier in list(obj.modifiers):
                    bpy.ops.object.modifier_apply(modifier=modifier.name)
    bpy.context.view_layer.update()
    corners = [
        obj.matrix_world @ vertex.co
        for obj in scene.objects
        if obj.type == "MESH"
        for vertex in obj.data.vertices
    ]
    low, high = (Vector(tuple(map(fn, zip(*corners)))) for fn in (min, max))
    center = (low + high) / 2
    length = high.x - low.x
    bpy.ops.export_scene.gltf(
        filepath=str(out / (name + ".glb")),
        export_texcoords=False,
        export_format="GLB",
    )
    scene.render.engine = "CYCLES"
    scene.cycles.use_denoising = False
    scene.cycles.samples = 8
    scene.render.resolution_x = 800
    scene.render.resolution_y = 560
    scene.render.resolution_percentage = 100
    scene.world = bpy.data.worlds.new("Sky")
    scene.world.color = (0.63, 0.71, 0.83)
    scene.view_settings.view_transform = "Standard"
    bpy.ops.mesh.primitive_plane_add(size=length * 240, location=(0, 0, low.z - 0.001))
    motor.finish("Ground", "d5c7ac")
    bpy.ops.object.light_add(type="SUN", location=(0, 0, 8))
    sun = bpy.context.object
    sun.rotation_euler = (0.55, -0.55, -0.15)
    sun.data.energy = 2.4
    sun.data.angle = 0.23
    bpy.ops.object.camera_add()
    camera = scene.camera = bpy.context.object
    camera.data.type = "ORTHO"
    aspect = scene.render.resolution_x / scene.render.resolution_y
    for view, direction in dict(
        front=(-0.72, -1, 0.59), back=(0.88, 1, 1.3), side=(0, -1, 0.01)
    ).items():
        camera.location = center + Vector(direction) * length
        camera.rotation_euler = (
            (center - camera.location).to_track_quat("-Z", "Y").to_euler()
        )
        # Fit the projected silhouette, including tall loads viewed from above.
        inverse = camera.rotation_euler.to_matrix().transposed()
        projected = [inverse @ (point - center) for point in corners]
        width, height, _ = [max(axis) - min(axis) for axis in zip(*projected)]
        offset = Vector(tuple((min(axis) + max(axis)) / 2 for axis in zip(*projected)))
        camera.location += inverse.transposed() @ offset
        camera.data.ortho_scale = max(
            length * 1.29, width * 1.06, height * aspect * 1.06
        )
        scene.render.filepath = str(out / f"{name}-{view}.png")
        bpy.ops.render.render(write_still=True)


args = sys.argv[sys.argv.index("--") + 1 :]
folder = Path(args[0]).resolve()
folder.mkdir(parents=True, exist_ok=True)
for model in args[1:]:
    build(model, folder)
