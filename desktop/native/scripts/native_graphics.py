"""Validate actual eframe graphics evidence, not a requested renderer setting."""
import argparse
import json
from pathlib import Path


def validate(graphics: dict, mode: str, pid: int | None = None) -> dict:
    if mode not in ("auto", "software", "hardware", "opengl"):
        raise ValueError("Unknown renderer mode")
    if not isinstance(graphics, dict) or graphics.get("initialized") is not True:
        raise ValueError("Actual renderer creation is unverified")
    if pid is not None and graphics.get("pid") != pid:
        raise ValueError("Renderer proof belongs to another process")
    if str(graphics.get("requested", "")).lower() != mode:
        raise ValueError("Requested mode does not match renderer proof")
    if graphics.get("platform") not in ("windows", "macos", "linux"):
        raise ValueError("Renderer platform is absent or unsupported")
    if graphics["platform"] != "windows" and mode not in ("auto", "opengl"):
        raise ValueError("CPU/GPU renderer selection is Windows-only")
    if mode == "opengl" or graphics["platform"] != "windows":
        if graphics.get("renderer") != "OpenGL":
            raise ValueError("Actual OpenGL context is unverified")
    else:
        adapter = graphics.get("selected", {})
        if graphics.get("renderer") != "Wgpu" or adapter.get("backend") != "Dx12":
            raise ValueError("Windows must use the actual DX12 renderer")
        if adapter.get("device_type") not in ("Cpu", "DiscreteGpu", "IntegratedGpu", "VirtualGpu", "Other"):
            raise ValueError("Adapter class is absent or unsupported")
        software = adapter.get("device_type") == "Cpu"
        if adapter.get("software") is not software:
            raise ValueError("Adapter class is inconsistent")
        if mode == "software" and not software:
            raise ValueError("Requested CPU rendering was replaced with GPU rendering")
        if mode == "hardware" and software:
            raise ValueError("Requested GPU rendering was replaced with CPU rendering")
    return graphics


def validate_matrix(report: dict, binary_sha256: str, repo: Path) -> dict:
    from native_sections import source_sections
    if report.get("platform") != "Windows" or report.get("passed") is not True or report.get("binary_sha256") != binary_sha256:
        raise ValueError("Graphics matrix does not qualify this executable")
    expected = {(mode, scene) for mode in ("auto", "software") for scene in ("home", "project")}
    cases = report.get("cases", [])
    actual = [(c.get("mode"), c.get("scene")) for c in cases]
    if len(actual) != len(set(actual)) or not expected.issubset(actual):
        raise ValueError("Auto/CPU home/project matrix is incomplete or duplicated")
    for case in cases:
        validate(case.get("graphics"), case["mode"])
        if case.get("exit_code") != 0 or case.get("orderly_shutdown") is not True:
            raise ValueError("Graphics case did not terminate normally")
        if case["scene"] == "project" and (case.get("rendered_sections") != source_sections(repo) or not case.get("scope")):
            raise ValueError("Native project was not rendered completely")
        if case["scene"] == "home" and (case.get("rendered_sections") or case.get("scope")):
            raise ValueError("Home unexpectedly activated a project")
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--smoke-report", type=Path, required=True)
    parser.add_argument("--mode", choices=["auto", "software", "hardware", "opengl"], required=True)
    args = parser.parse_args()
    report = json.loads(args.smoke_report.read_text(encoding="utf-8-sig"))
    validate(report.get("graphics"), args.mode, report["pid"])
    print("Actual renderer evidence PASS: " + args.mode)
