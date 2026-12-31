"""The shape of the tube in fixtures/tube.*: 12 sides, 4 floors and two lids, 1 x 1 x 2 meters, with
Z up. Both scripts that write it start from here."""

import math

SIDES, FLOORS = 12, 4


def tube():
    """The vertices, the faces as numbers of vertices, and a UV for every corner of every face"""
    vertices, faces, uvs = [], [], []
    for floor in range(FLOORS + 1):
        for side in range(SIDES):
            angle = 2 * math.pi * side / SIDES
            z = 2 * floor / FLOORS
            vertices.append((math.cos(angle) / 2, math.sin(angle) / 2, z))
    for floor in range(FLOORS):
        for side in range(SIDES):
            a, b = floor * SIDES + side, floor * SIDES + (side + 1) % SIDES
            faces.append((a, b, b + SIDES, a + SIDES))
            left, right = side / SIDES, (side + 1) / SIDES
            low, high = floor / FLOORS, (floor + 1) / FLOORS
            uvs += [(left, low), (right, low), (right, high), (left, high)]
    top = FLOORS * SIDES
    for lid in (range(SIDES - 1, -1, -1), range(top, top + SIDES)):
        faces.append(tuple(lid))
        uvs += [(0.5 + vertices[i][0], 0.5 + vertices[i][1]) for i in lid]
    return vertices, faces, uvs


def shares(vertices):
    """How much of every vertex follows the upper bone. The lower one has the rest."""
    return [min(1, max(0, z - 0.5)) for _, _, z in vertices]


def wide(vertices):
    """The morph target, with a wider top"""
    return [(x * 2, y * 2, z) if z == 2 else (x, y, z) for x, y, z in vertices]
