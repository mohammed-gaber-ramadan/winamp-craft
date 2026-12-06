"""Offline Demucs adapter: interleaved stereo little-endian float32, 44100 Hz.
Only a trusted local checkpoint is loaded; there are no implicit downloads.
"""
import argparse
import json
import os
from pathlib import Path
import sys
import time
from types import SimpleNamespace


def report(**values):
    print(json.dumps(values, ensure_ascii=True), flush=True)


def separate(input_path, model_path, output, requested="auto"):
    import numpy as np
    import torch
    import demucs.apply as apply
    from demucs.states import load_model
    from importlib.metadata import version

    if version("demucs") != "4.0.1":
        raise RuntimeError("Install Demucs 4.0.1 using the Karaoke setup guide.")
    if not model_path.is_file() or model_path.name not in ("955717e8.th", "955717e8-8726e21a.th"):
        raise RuntimeError("Missing htdemucs checkpoint (955717e8). See Karaoke setup.")
    model = load_model(model_path)
    if model.samplerate != 44100 or model.audio_channels != 2:
        raise RuntimeError("The selected model must use 44100 Hz stereo.")
    model.eval()
    torch.set_num_threads(max(1, min(4, (os.cpu_count() or 2) // 2)))
    torch.manual_seed(0)
    mix = torch.from_numpy(np.fromfile(input_path, dtype="<f4").reshape(-1, 2).T.copy())
    ref = mix.mean(0)
    mean, std = ref.mean(), ref.std().clamp_min(1e-6)
    normalized = (mix - mean) / std
    backend = "cuda" if requested != "cpu" and torch.cuda.is_available() else "cpu"

    if requested != "cpu" and backend == "cpu":
        report(backend="cpu", fallback_reason="CUDA is unavailable in the selected runtime.",
               message="Retrying on CPU")

    def progress(items, **_):
        total = len(items)
        for index, item in enumerate(items):
            yield item
            report(progress=0.2 + 0.7 * (index + 1) / max(1, total), backend=backend,
                   message="Separating vocals and accompaniment")

    apply.tqdm = SimpleNamespace(tqdm=progress)

    def infer(device):
        report(progress=0.2, backend=device, message="Separating vocals and accompaniment")
        with torch.inference_mode():
            return apply.apply_model(model, normalized[None], device=device, shifts=0,
                                     split=True, segment=7.8, overlap=0.25,
                                     num_workers=0, progress=True)[0] * std + mean

    try:
        stems = infer(backend)
    except RuntimeError as error:
        if backend != "cuda":
            raise
        report(message="Retrying on CPU", backend="cpu", fallback_reason=str(error))
        backend = "cpu"
        model.to("cpu")
        torch.cuda.empty_cache()
        stems = infer("cpu")
    vocal_index = model.sources.index("vocals")
    vocals = stems[vocal_index]
    accompaniment = stems[[i for i in range(len(model.sources)) if i != vocal_index]].sum(0)
    frames = mix.shape[-1]
    for name, tensor in [("vocals", vocals), ("accompaniment", accompaniment)]:
        data = tensor.cpu().numpy().T.astype("<f4")
        if data.shape != (frames, 2) or not np.isfinite(data).all():
            raise RuntimeError("Separation produced invalid or unsynchronized audio.")
        data.tofile(output / (name + ".f32"))
    result = {"backend": backend, "frames": frames,
              "device": torch.cuda.get_device_name(0) if backend == "cuda" else "CPU"}
    (output / "result.json").write_text(json.dumps(result), encoding="utf-8")
    report(progress=1.0, backend=backend, message="Separation complete")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--device", choices=["auto", "cpu"], default="auto")
    args = parser.parse_args()
    start = time.monotonic()
    try:
        separate(args.input, args.model, args.output, args.device)
        report(seconds=time.monotonic() - start)
    except Exception as exc:
        report(error=f"{type(exc).__name__}: {exc}. Check Karaoke setup, then Retry.")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())