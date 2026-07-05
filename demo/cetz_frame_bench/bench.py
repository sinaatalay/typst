from __future__ import annotations

import argparse
import json
import statistics
import subprocess
import time
from pathlib import Path


ROOT = Path(__file__).resolve().parent
SCENE = ROOT / "scene.typ"
OUT = ROOT / "out"


def render_frame(frame: int, fmt: str, ppi: int | None) -> float:
    suffix = "png" if fmt == "png" else "svg"
    output = OUT / fmt / f"frame-{frame:04d}.{suffix}"
    output.parent.mkdir(parents=True, exist_ok=True)

    command = [
        "typst",
        "compile",
        "--input",
        f"frame={frame}",
        "--format",
        fmt,
    ]
    if fmt == "png" and ppi is not None:
        command.extend(["--ppi", str(ppi)])
    command.extend([str(SCENE), str(output)])
    start = time.perf_counter()
    subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.DEVNULL)
    return time.perf_counter() - start


def benchmark(fmt: str, frames: int, warmup: int, ppi: int | None) -> dict[str, float | int | str | None]:
    for frame in range(warmup):
        render_frame(frame, fmt, ppi)

    samples = [render_frame(frame + warmup, fmt, ppi) for frame in range(frames)]
    mean = statistics.fmean(samples)
    median = statistics.median(samples)
    return {
        "format": fmt,
        "ppi": ppi if fmt == "png" else None,
        "frames": frames,
        "warmup": warmup,
        "mean_ms": mean * 1000,
        "median_ms": median * 1000,
        "min_ms": min(samples) * 1000,
        "max_ms": max(samples) * 1000,
        "fps_from_mean": 1 / mean,
        "fps_from_median": 1 / median,
    }


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--frames", type=int, default=30)
    parser.add_argument("--warmup", type=int, default=3)
    parser.add_argument("--format", choices=["svg", "png"], action="append", dest="formats")
    parser.add_argument("--ppi", type=int, default=None)
    args = parser.parse_args()

    formats = args.formats or ["svg", "png"]
    results = [benchmark(fmt, args.frames, args.warmup, args.ppi) for fmt in formats]
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
