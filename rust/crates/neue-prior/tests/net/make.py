"""Makes `tiny.onnx` and `tiny.json`: the trainer's own network, a sixteenth as wide, trained for a moment on the synthetic run
its self test makes, exported by its own export, and what ONNX Runtime answers it with for batches of several shapes.

    PYTHONPATH=tools/mapper-train python rust/crates/neue-prior/tests/net/make.py

Needs what the trainer needs (torch, numpy, onnx, onnxruntime). Every card in it is a number of the self test's own.
"""

import json
import os
import tempfile

from mapper_train import export, model, schema, selftest
from mapper_train.train import resolve_config, train

HERE = os.path.dirname(os.path.abspath(__file__))
# Batch, tokens, moves: one position alone, several, a full one as the app cuts it, and one with nothing on the table.
SHAPES = [(1, 1, 1), (1, 40, 9), (3, 23, 9), (8, 128, 64), (2, 60, 1)]


def main() -> None:
    model.TIERS["S"] = model.Tier(d=16, layers=2, heads=4)
    out = os.path.join(HERE, "tiny.onnx")
    with tempfile.TemporaryDirectory() as work:
        run_dir = os.path.join(work, "run")
        selftest.write_synthetic_run(run_dir, positions=600)
        cfg = resolve_config({"lr": 3e-3, "batch": 32, "epochs": 20, "warmup_steps": 20, "device": "cpu", "seed": 1})
        run = schema.load_run(run_dir, cfg["val_fraction"])
        done = train(run, os.path.join(work, "out"), "S", cfg, emit=lambda e: None)
        said = export.export(done["checkpoint"], out)
        assert said["ok"], said
    vocab = selftest.CARDS + 2
    cases = []
    for i, (b, t, m) in enumerate(SHAPES):
        batch = export.sample_batch(vocab, b, t, m, seed=10 + i)
        policy, value = export._ort_outputs(out, batch)
        flat = {k: v.reshape(-1).tolist() for k, v in batch.items()}
        cases.append({"batch": b, "tokens_at": t, "moves_at": m, **flat,
                      "policy": policy.reshape(-1).tolist(), "value": value.reshape(-1).tolist()})
    with open(os.path.join(HERE, "tiny.json"), "w", encoding="utf-8") as f:
        json.dump({"vocab_hash": said["vocab_hash"], "heads": said["heads"].split(","), "cases": cases}, f)
        f.write("\n")
    print(os.path.getsize(out), said["fp32_max_abs_diff"])


if __name__ == "__main__":
    main()
