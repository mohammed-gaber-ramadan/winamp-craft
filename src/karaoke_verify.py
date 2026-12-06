"""Verify trusted model bytes and runtime before the UI reports Ready."""
import hashlib
import json
from pathlib import Path
import sys
from importlib.metadata import version

def verify(model_path, gpu=False, allow_cpu=False):
    import torch
    from demucs.states import load_model
    assert sys.version_info[:2] == (3, 11), "Python 3.11 is required"
    assert version("demucs") == "4.0.1", "Demucs 4.0.1 is required"
    assert torch.__version__.split("+")[0] == "2.5.1", "PyTorch 2.5.1 is required"
    path = Path(model_path)
    with path.open("rb") as model_file:
        digest = hashlib.file_digest(model_file, "sha256").hexdigest()
    assert digest == "8726e21a993978c7ba086d3872e7608d7d5bfca646ca4aca459ffda844faa8b4", "Model checksum failed; retry setup"
    model = load_model(path)
    assert model.samplerate == 44100 and model.audio_channels == 2 and "vocals" in model.sources, "Invalid model"
    model.eval()
    fallback = ""
    if gpu:
        try:
            assert torch.cuda.is_available(), "CUDA unavailable: install a compatible NVIDIA driver"
            model.to("cuda")
            assert (torch.ones(16, device="cuda") * 2).sum().item() == 32
        except (AssertionError, RuntimeError) as error:
            if not allow_cpu:
                raise
            model.to("cpu")
            gpu = False
            fallback = f" (CPU fallback: {error})"
    print(json.dumps({"verified": True, "cpu": not gpu, "message": "Ready · " + (torch.cuda.get_device_name(0) if gpu else "CPU") + fallback}), flush=True)

if __name__ == "__main__":
    try:
        verify(sys.argv[1], "--gpu" in sys.argv[2:], "--allow-cpu" in sys.argv[2:])
    except Exception as error:
        print(json.dumps({"error": str(error)}), flush=True)
        sys.exit(1)
