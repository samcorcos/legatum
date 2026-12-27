"""Two generations of road freight, facing -X, wheels on Z=0."""

from math import cos, pi, sin
import horse
import bpy
from mathutils import Matrix

IRON = "293439"
TIRE = "1b2025"
GLASS = "224153"
STEEL = "98a5a2"
CREAM = "ffedc3"
GOLD = "d89b3a"
RED = "a94732"
TEAL = "30696a"
OAK = "ad5728"


def finish(name, color, edge=0):
    obj = bpy.context.object
    obj.name = name
    mat = bpy.data.materials.get(color) or bpy.data.materials.new(color)
    mat.diffuse_color = [*(pow(c / 255, 2.2) for c in bytes.fromhex(color)), 1]
    obj.data.materials.append(mat)
    if edge:
        bevel = obj.modifiers.new("Painted edges", "BEVEL")
        bevel.width = edge
        bevel.segments = 2
    return obj


def box(name, color, pos, size, edge=0):
    bpy.ops.mesh.primitive_cube_add(size=1, location=pos)
    obj = bpy.context.object
    obj.data.transform(Matrix.Diagonal((*size, 1)))
    return finish(name, color, edge)


def wheelset(x, y, radius, hub):
    box("Axle", IRON, (x, 0, radius), (0.14, 2 * y, 0.14))
    for side in (-1, 1):
        for part, paint, offset, scale, depth in (
            ("Tyre", TIRE, 0, 1, 0.61),
            ("Rim", hub, 0.31, 0.62, 0.08),
            ("Hub", CREAM, 0.36, 0.29, 0.12),
        ):
            bpy.ops.mesh.primitive_cylinder_add(
                vertices=16,
                radius=radius * scale,
                depth=radius * depth,
                location=(x, side * (y + radius * offset), radius),
                rotation=(pi / 2, 0, 0),
            )
            finish(part, paint, radius * 0.06 if part == "Tyre" else 0)


def lorry():
    box("Frame", IRON, (0, 0, 0.56), (4.72, 1.08, 0.26))
    for x in (-1.8, 1.45):
        wheelset(x, 0.73, 0.44, RED)
    bonnet = box("Bonnet", TEAL, (-1.77, 0, 1.09), (1.13, 1.24, 0.84), 0.13)
    for vertex in bonnet.data.vertices:
        if vertex.co.x < 0:
            vertex.co.y *= 0.76
    box("Radiator surround", GOLD, (-2.32, 0, 1.09), (0.13, 0.99, 0.82), 0.07)
    box("Radiator", IRON, (-2.39, 0, 1.09), (0.04, 0.83, 0.67))
    for i in range(-1, 2):
        box("Fin", STEEL, (-2.42, i * 0.23, 1.09), (0.03, 0.07, 0.61))
    box("Bumper", IRON, (-2.40, 0, 0.55), (0.14, 1.85, 0.15), 0.03)
    box("Cab", TEAL, (-0.79, 0, 1.02), (1.1, 1.53, 0.93), 0.06)
    box("Windows", GLASS, (-0.79, 0, 1.76), (1.02, 1.45, 0.6), 0.04)
    box("Cab roof", "d8c49f", (-0.84, 0, 2.1), (1.28, 1.68, 0.15), 0.065)
    box("Bed", "603620", (1.14, 0, 0.97), (2.72, 1.73, 0.15))
    for side in (-1, 1):
        box("Bed bearer", "583524", (1.1, side * 0.46, 0.79), (2.59, 0.16, 0.23))
        for x in (-1.27, -0.32):
            box("Pillar", TEAL, (x, side * 0.72, 1.76), (0.1, 0.1, 0.64))
        box("Coachline", GOLD, (-0.79, side * 0.77, 1.41), (1.03, 0.03, 0.075))
        box("Step", IRON, (-0.77, side * 0.85, 0.54), (1.04, 0.37, 0.1))
        # Follow the tyre with a rolled mudguard and mount a brass lamp above it.
        for i in range(-4, 5):
            angle = i * 0.25
            center = (-1.8 + 0.54 * sin(angle), side * 0.72, 0.44 + 0.54 * cos(angle))
            box("Wing", TEAL, center, (0.16, 0.46, 0.085), 0.012).rotation_euler.y = (
                angle
            )
        box("Lamp bracket", IRON, (-2.23, side * 0.58, 1.09), (0.08, 0.28, 0.09))
        for x, radius, depth, colour in (
            (-2.27, 0.155, 0.19, GOLD),
            (-2.37, 0.126, 0.04, CREAM),
        ):
            bpy.ops.mesh.primitive_cylinder_add(
                vertices=12,
                radius=radius,
                depth=depth,
                location=(x, side * 0.68, 1.14),
                rotation=(0, pi / 2, 0),
            )
            finish("Headlamp", colour)
        for i in range(3):
            z = 1.13 + 0.195 * i
            box("Plank", OAK, (1.14, side * 0.83, z), (2.71, 0.075, 0.13))
            box("End board", OAK, (1.14 + side * 1.315, 0, z), (0.075, 1.6, 0.13))
        for i in range(4):
            box(
                "Stake",
                "68361f",
                (-0.06 + i * 0.8, side * 0.89, 1.33),
                (0.09, 0.08, 0.72),
            )
        for i in range(3):
            turn = Matrix.Rotation(side * 0.06 + (pi if i == 2 else 0), 3, "Z")
            horse.sack(
                "Grain sack",
                (0.33 + i * 0.81, side * 0.37, 1.31),
                (0.88, 0.74, 0.56),
                turn,
                i + side * 3,
            )
    for i in range(2):
        turn = Matrix.Rotation(0.12 if i else -0.13, 3, "Z")
        horse.sack(
            "Top sack", (0.61 + i * 1.05, 0, 1.72), (1.12, 0.8, 0.54), turn, 10 + i
        )


def semi():
    box("Tractor frame", IRON, (-2.33, 0, 0.49), (3.15, 1.04, 0.30))
    box("Trailer frame", IRON, (0.95, 0, 0.75), (5.97, 1.05, 0.17))
    box("Fifth wheel", IRON, (-1.43, 0, 0.63), (0.75, 0.92, 0.13))
    box("Bogie", IRON, (3, 0, 0.49), (1.12, 1.08, 0.38))
    for x in (-3.19, -1.87, -1.07, 2.6, 3.4):
        wheelset(x, 0.65, 0.355, STEEL)
    box("Cab", RED, (-3.16, 0, 1.03), (1.66, 1.61, 0.8), 0.11)
    box("Sleeper", RED, (-2.59, 0, 1.73), (0.57, 1.6, 1.05), 0.08)
    box("Wraparound glass", GLASS, (-3.39, 0, 1.73), (1.1, 1.54, 0.67), 0.09)
    box("Roof", RED, (-3.15, 0, 2.1), (1.62, 1.67, 0.2), 0.075)
    box(
        "Wind deflector", RED, (-3, 0, 2.28), (1.21, 1.53, 0.39), 0.15
    ).rotation_euler.y = -0.16
    box("Bumper", STEEL, (-3.96, 0, 0.53), (0.13, 1.63, 0.24), 0.05)
    box("Grille", IRON, (-3.99, 0, 0.94), (0.08, 1.05, 0.83), 0.035)
    for i in range(4):
        box("Louvre", STEEL, (-4.04, 0, 0.68 + i * 0.16), (0.03, 0.98, 0.045))
    box("Box trailer", "e2d4b8", (0.99, 0, 1.72), (6.02, 1.69, 1.79), 0.045)
    box("Trailer roof", "b6ad98", (0.99, 0, 2.61), (6.02, 1.69, 0.06), 0.02)
    for i in range(7):
        box("Roof rib", "d3c7b1", (-1.86 + 0.95 * i, 0, 2.65), (0.12, 1.68, 0.04))
    for side in (-1, 1):
        box("Guard bracket", IRON, (3.89, side * 0.44, 0.61), (0.12, 0.1, 0.32))
        box("Headlight", CREAM, (-4, side * 0.655, 0.8), (0.07, 0.24, 0.15), 0.025)
        box("Pillar", RED, (-3.87, side * 0.748, 1.74), (0.075, 0.075, 0.63))
        box("Mirror arm", IRON, (-3.77, side * 0.87, 1.87), (0.05, 0.28, 0.05))
        box("Mirror", IRON, (-3.77, side * 0.99, 1.74), (0.09, 0.13, 0.29), 0.025)
        box("Stripe", GOLD, (-3.16, side * 0.807, 1.17), (1.51, 0.03, 0.1))
        box("Tank", STEEL, (-2.5, side * 0.62, 0.43), (0.52, 0.36, 0.4), 0.055)
        box("Skirt", IRON, (0.77, side * 0.72, 0.57), (2.84, 0.12, 0.55))
        for i in range(7):
            box(
                "Flute",
                "dfceb0",
                (-1.86 + 0.95 * i, side * 0.85, 1.93),
                (0.12, 0.027, 1.25),
            )
        box("Freight band", GOLD, (0.99, side * 0.851, 1.17), (5.98, 0.032, 0.24))
        box("Rail", STEEL, (0.99, side * 0.85, 0.89), (6.0, 0.05, 0.1))
        box("Rear door", CREAM, (4.01, side * 0.417, 1.74), (0.045, 0.8, 1.66))
        box("Lock bar", STEEL, (4.05, side * 0.22, 1.74), (0.05, 0.05, 1.61))
        box("Tail light", RED, (4, side * 0.63, 0.75), (0.1, 0.32, 0.13))
    box("Rear guard", IRON, (3.94, 0, 0.48), (0.1, 1.58, 0.12))
