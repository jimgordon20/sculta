"""Parity and error-reporting tests for #886 (typed Python CAD API)."""

from __future__ import annotations

import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from sculta_api import (
    Assembly,
    ScultaOperationError,
    _run_sculta,
    box,
    cylinder,
    hull,
    merge,
    sphere,
)


class TestScultaPythonApi(unittest.TestCase):
    def test_plate_parity_bores_step_and_immutability(self) -> None:
        plate = box(40, 30, 6, unit="mm")
        for idx, x in enumerate((-12, 12)):
            plate = plate.cut(
                cylinder(radius=3, height=10).translated(x, 0, 0),
                label=f"cut_iter_{idx}",
            )

        stats = plate.inspect()
        self.assertTrue(stats.watertight)
        self.assertEqual(stats.non_manifold_edges, 0)
        self.assertEqual(stats.genus, 2)

        bores = plate.bores(axis="z")
        self.assertEqual(len(bores), 2)
        for b in bores:
            self.assertAlmostEqual(b.diameter, 6.0, delta=0.05)
        xs = sorted(b.center[0] for b in bores)
        self.assertAlmostEqual(xs[0], -12.0, delta=0.05)
        self.assertAlmostEqual(xs[1], 12.0, delta=0.05)

        # Parity check against raw Sculta-Pipe script
        raw_pipe = (
            'units("mm")\n'
            "plate = box(40, 30, 6)\n"
            "  | cut(cyl(3, 10, at=(-12, 0, 0)))\n"
            "  | cut(cyl(3, 10, at=(12, 0, 0)))\n"
        )
        raw_res = _run_sculta(raw_pipe, strict=True)
        raw_vol = float(raw_res["parts"]["plate"]["volume"])
        self.assertAlmostEqual(stats.volume, raw_vol, delta=1e-3)

        # STEP export & multi-part Assembly export
        with tempfile.TemporaryDirectory() as tmp:
            step_path = Path(tmp) / "plate.step"
            plate.export_step(step_path)
            step_text = step_path.read_text(encoding="utf-8")
            self.assertIn("MANIFOLD_SOLID_BREP", step_text)
            self.assertIn("MILLI", step_text)

            asm = Assembly(unit="mm").add("plate", plate).add("pin", cylinder(2.5, 12, unit="mm"))
            glb_path = Path(tmp) / "asm.glb"
            asm_res = asm.export(glb_path)
            self.assertTrue(asm_res["ok"])
            self.assertIn("plate", asm_res["parts"])
            self.assertIn("pin", asm_res["parts"])
            self.assertGreater(glb_path.stat().st_size, 200)

        # Failing cut identifies the loop iteration label and leaves `plate` immutable & usable
        bad = plate.cut(box(100, 100, 100, unit="mm"), label="wipeout_iter_3")
        with self.assertRaises(ScultaOperationError) as ctx:
            bad.inspect()
        self.assertEqual(ctx.exception.operation, "wipeout_iter_3")
        self.assertIn("wipeout_iter_3", str(ctx.exception))
        # Original `plate` is untouched and still inspects cleanly
        self.assertAlmostEqual(plate.volume(), raw_vol, delta=1e-3)

    def test_mismatched_units_are_rejected(self) -> None:
        plate = box(100, 100, 10, unit="mm")
        pin = cylinder(radius=1, height=50, unit="in")
        combine = {
            "cut": lambda: plate.cut(pin),
            "add": lambda: plate.add(pin),
            "intersect": lambda: plate.intersect(pin),
            "hull": lambda: hull(plate, pin),
            "merge": lambda: merge(plate, pin),
            "hull unit": lambda: hull(plate, unit="in"),
            "Assembly": lambda: Assembly(unit="mm").add("pin", pin),
            "nested": lambda: plate.cut(box(1, 1, 1).add(pin)),
        }
        for name, build in combine.items():
            with self.subTest(name), self.assertRaisesRegex(ValueError, "units do not match"):
                build()

        asm = Assembly().add("plate", plate)
        with self.assertRaises(ValueError):
            asm.add("pin", pin)
        self.assertNotIn("pin", asm.to_pipe()[0])

    def test_unspecified_and_equivalent_units_combine(self) -> None:
        self.assertEqual(box(1, 1, 1).unit, "m")
        self.assertEqual(box(9, 9, 9, unit="mm").cut(cylinder(1, 20)).unit, "mm")
        self.assertEqual(box(9, 9, 9).cut(cylinder(1, 20, unit="mm")).unit, "mm")
        self.assertEqual(hull(box(1, 1, 1), sphere(1, unit="cm")).unit, "cm")
        self.assertEqual(box(9, 9, 9, unit="in").cut(cylinder(1, 20, unit="Inches")).unit, "in")
        self.assertIn('units("mm")', Assembly(unit="mm").add("pin", cylinder(1, 2)).to_pipe()[0])
        self.assertIn('units("mm")', Assembly().add("b", box(1, 1, 1, unit="mm")).to_pipe()[0])
        self.assertIn('units("m")', Assembly().add("b", box(1, 1, 1)).to_pipe()[0])

    def test_invalid_arguments_name_the_argument(self) -> None:
        cube = box(1, 1, 1)
        nan, inf = float("nan"), float("inf")
        cases = {
            "material name": lambda: cube.material('Steel "A36"'),
            "bevel edges": lambda: cube.bevel("top\nrim", 0.1),
            "material color": lambda: cube.material("steel", color=(nan, 0, 0)),
            "material roughness": lambda: cube.material("steel", roughness=inf),
            "bevel width": lambda: cube.bevel("vertical", nan),
            "shell thickness": lambda: cube.shell(inf),
            "translation": lambda: cube.translated(0, -inf, 0),
            "rotation angle": lambda: cube.rotated(0, 0, nan),
            "scale factor": lambda: cube.scaled(nan),
            "box_uv scale": lambda: cube.box_uv(nan),
            "box size": lambda: box(nan, 1, 1),
            "box z0": lambda: box(1, 1, 1, z0=nan),
            "cylinder radius": lambda: cylinder(nan, 1),
            "cylinder height": lambda: cylinder(1, inf),
            "sphere radius": lambda: sphere(nan),
        }
        for argument, build in cases.items():
            with self.subTest(argument), self.assertRaisesRegex(ValueError, f"^{argument} must"):
                build()

        self.assertTrue(cube.material("Steel A36").bevel("vertical", 0.1).inspect().watertight)


if __name__ == "__main__":
    unittest.main()
