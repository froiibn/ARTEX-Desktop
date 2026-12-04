"""A screenshot alone cannot qualify software rendering or stale GPU evidence."""
from copy import deepcopy
import unittest
from native_graphics import validate


class GraphicsProofTests(unittest.TestCase):
    def setUp(self):
        self.cpu = {"pid":123,"requested":"Software","platform":"windows", "initialized":True,
                    "renderer":"Wgpu","selected":{"backend":"Dx12","device_type":"Cpu","software":True}}

    def test_actual_cpu_and_explicit_gl_are_accepted(self):
        validate(self.cpu,"software",123)
        validate({"pid":123,"requested":"OpenGl","platform":"windows","initialized":True,"renderer":"OpenGL"},"opengl",123)

    def test_wrong_backend_gpu_instead_of_cpu_uninitialized_and_stale_are_rejected(self):
        for change in [lambda r:r.update(initialized=False),lambda r:r.update(pid=124),
                       lambda r:r.update(requested="Auto"),lambda r:r.pop("platform"),lambda r:r.update(renderer="OpenGL"),
                       lambda r:r["selected"].update(backend="Vulkan"),
                       lambda r:r["selected"].update(device_type="DiscreteGpu",software=False),
                       lambda r:r["selected"].update(device_type="unknown"),lambda r:r["selected"].update(software=False)]:
            r=deepcopy(self.cpu);change(r)
            with self.assertRaises(ValueError):validate(r,"software",123)

    def test_auto_accepts_both_classes_but_hardware_rejects_cpu(self):
        self.cpu["requested"]="Auto"
        validate(self.cpu,"auto",123)
        self.cpu["requested"]="Hardware"
        with self.assertRaises(ValueError):validate(self.cpu,"hardware",123)
        self.cpu["selected"].update(device_type="DiscreteGpu",software=False)
        validate(self.cpu,"hardware",123)

    def test_matrix_requires_both_scenes_and_cpu_with_matching_binary(self):
        from pathlib import Path
        from native_graphics import validate_matrix
        from native_sections import source_sections
        repo=Path(__file__).resolve().parents[3]
        cases=[]
        for mode in ("auto","software"):
            for scene in ("home","project"):
                g=deepcopy(self.cpu);g["requested"]=mode
                cases.append({"mode":mode,"scene":scene,"graphics":g,"exit_code":0,
                              "orderly_shutdown":True,"scope":"fixture-project" if scene=="project" else None,
                              "rendered_sections":source_sections(repo) if scene=="project" else []})
        matrix={"platform":"Windows","passed":True,"binary_sha256":"fixture-digest","cases":cases}
        validate_matrix(matrix,"fixture-digest",repo)
        for mutate in (lambda r:r["cases"].pop(),lambda r:r.update(platform="Linux"),lambda r:r.update(binary_sha256="other"),
                       lambda r:r["cases"][1].update(rendered_sections=[]),
                       lambda r:r["cases"][0].update(scope="unexpected"),
                       lambda r:r["cases"].append(deepcopy(r["cases"][0]))):
            broken=deepcopy(matrix);mutate(broken)
            with self.assertRaises(ValueError):validate_matrix(broken,"fixture-digest",repo)
