#!/usr/bin/env python3
"""Check the native-project E2E ledger against the canonical 81 tool inventory.

Only successful test logs qualify. Legacy TOOL_ACCEPT lines, registration and
negative-only checks never become positive native-project acceptance evidence.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re

REPO = Path(__file__).resolve().parents[3]


def verify(logs: list[Path]) -> dict:
    contract = REPO / "desktop/contracts/tools.v1.json"
    names = {t["name"] for t in json.loads(contract.read_text(encoding="utf-8"))["tools"]}
    accepted: dict[str, list[dict]] = {}
    sources = []
    for log in logs:
        raw = log.read_bytes()
        text = raw.decode("utf-8-sig")
        if not re.search(r"test result: ok\. \d+ passed; 0 failed;", text) or "test result: FAILED" in text:
            raise ValueError(f"Not a passing test log: {log}")
        sources.append({"file": log.name, "sha256": hashlib.sha256(raw).hexdigest()})
        for line in text.splitlines():
            if "PROJECT_TOOL_ACCEPT " not in line:
                continue
            row = json.loads(line.split("PROJECT_TOOL_ACCEPT ", 1)[1])
            if row["tool"] not in names:
                raise ValueError(f"Unregistered tool: {row['tool']}")
            for flag in ("actual_execution_result", "actual_result_display", "readonly_reopen", "unrelated_target_unchanged"):
                if row.get(flag) is not True:
                    raise ValueError(f"Incomplete path {row['tool']}: {flag}")
            for key, prefix in (("task", "task"), ("target", "target"), ("conversation", "conversation"), ("batch", "analysisbatch"), ("invocation", "invocation"), ("run_id", "run")):
                if not re.fullmatch(prefix + r"_[0-9a-f]{32}", row.get(key, "")):
                    raise ValueError(f"Missing actual {key}: {row['tool']}")
            if not row.get("semantic_marker") or not row.get("case"):
                raise ValueError(f"Missing business/display oracle: {row['tool']}")
            if not re.fullmatch(r"[0-9a-f]{64}", row.get("result_ref", {}).get("sha256", "")):
                raise ValueError(f"Missing durable result hash: {row['tool']}")
            row["log"] = log.name
            accepted.setdefault(row["tool"], []).append(row)
    return {"schema_version": 1, "contract_sha256": hashlib.sha256(contract.read_bytes()).hexdigest(),
            "expected": len(names), "accepted": len(accepted), "missing": sorted(names - accepted.keys()),
            "scope": "Windows isolated actual native UI/service/domain/host/SQLite/reopen; local protocol providers, synthetic memory secrets",
            "logs": sources, "tools": [{"tool": name, "status": "passed" if name in accepted else "not_verified", "evidence": accepted.get(name, [])} for name in sorted(names)]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--log", type=Path, nargs="+", required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--require-complete", action="store_true")
    args = parser.parse_args()
    result = verify(args.log)
    args.out.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({k: result[k] for k in ("expected", "accepted", "missing")}, ensure_ascii=False))
    if args.require_complete and result["missing"]:
        raise SystemExit(1)
