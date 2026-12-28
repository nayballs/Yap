"""LoRA fine-tune of Qwen3.5-4B on extracted Yap Chat calls (extract.py), then merge
the LoRA into a copy of the original safetensors (every other tensor, the MTP head
and the vision tower included, kept byte for byte) for llama.cpp's converter.

    python train.py --base <hf dir> --data train.jsonl --out <dir> [--epochs 2]

Loss only on the answer tokens of each call. The logits are computed only at
those positions, so a 12k-token request fits a 16 GB card.
"""
import argparse
import json
import math
import os
import random
import shutil
import time

import torch
from safetensors.torch import load_file, save_file
from transformers import AutoModelForImageTextToText, AutoTokenizer
from peft import LoraConfig, get_peft_model

TARGETS = ["q_proj", "k_proj", "v_proj", "o_proj", "gate_proj", "up_proj", "down_proj",
           "in_proj_qkvz", "in_proj_ba", "in_proj_qkv", "in_proj_z", "in_proj_a", "in_proj_b", "out_proj"]


def norm_msgs(msgs):
    out = []
    for m in msgs:
        m = dict(m)
        if m.get("tool_calls"):
            tcs = []
            for tc in m["tool_calls"]:
                f = dict(tc["function"])
                if isinstance(f.get("arguments"), str):
                    try:
                        f["arguments"] = json.loads(f["arguments"])
                    except Exception:
                        pass
                tcs.append({**tc, "function": f})
            m["tool_calls"] = tcs
        if m.get("content") is None:
            m["content"] = ""
        if isinstance(m.get("content"), list):  # pictures: keep the text parts only
            m["content"] = "\n".join(p.get("text", "") for p in m["content"] if p.get("type") == "text")
        out.append(m)
    return out


def encode(tok, row, max_len):
    msgs = norm_msgs(row["messages"])
    tgt = norm_msgs([row["target"]])[0]
    kw = dict(tools=row.get("tools"), tokenize=False, enable_thinking=False)
    prefix = tok.apply_chat_template(msgs, add_generation_prompt=True, **kw)
    full = tok.apply_chat_template(msgs + [tgt], add_generation_prompt=False, **kw)
    if not full.startswith(prefix):
        return None, "prefix"
    # The template ends an assistant turn with <|im_end|>\n: learn through <|im_end|>.
    answer = full[len(prefix):]
    cut = answer.find("<|im_end|>")
    answer = answer[: cut + len("<|im_end|>")] if cut >= 0 else answer
    p = tok(prefix, add_special_tokens=False)["input_ids"]
    a = tok(answer, add_special_tokens=False)["input_ids"]
    if len(p) + len(a) > max_len:
        return None, "long"
    return (p, a), None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", required=True)
    ap.add_argument("--data", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--epochs", type=float, default=2)
    ap.add_argument("--lr", type=float, default=1e-4)
    ap.add_argument("--rank", type=int, default=16)
    ap.add_argument("--max-len", type=int, default=12288)
    ap.add_argument("--accum", type=int, default=8)
    ap.add_argument("--limit", type=int, default=0)
    a = ap.parse_args()
    random.seed(0)
    torch.manual_seed(0)
    os.makedirs(a.out, exist_ok=True)

    tok = AutoTokenizer.from_pretrained(a.base)
    rows = [json.loads(l) for l in open(a.data, encoding="utf-8")]
    data, skipped = [], {}
    for r in rows:
        e, why = encode(tok, r, a.max_len)
        if e:
            data.append(e)
        else:
            skipped[why] = skipped.get(why, 0) + 1
    if a.limit:
        data = data[: a.limit]
    print(f"{len(data)} examples, skipped {skipped}; answer tokens {sum(len(x[1]) for x in data)}", flush=True)

    model = AutoModelForImageTextToText.from_pretrained(a.base, dtype=torch.bfloat16, device_map={"": 0})
    model.config.use_cache = False
    lm = model.model.language_model
    head = model.lm_head
    # LoRA only on the language model's layers (not the vision tower, not MTP).
    names = sorted({n.split(".")[-1] for n, m in lm.named_modules() if isinstance(m, torch.nn.Linear)})
    targets = [t for t in TARGETS if t in names]
    print("linear names:", names, "-> targets:", targets, flush=True)
    cfg = LoraConfig(r=a.rank, lora_alpha=a.rank * 2, lora_dropout=0.05, target_modules=targets,
                     layers_to_transform=None, bias="none")
    # Restrict to the language model by regex on the module path.
    cfg.target_modules = r".*language_model\.layers\.\d+\..*\.(" + "|".join(targets) + r")$"
    model = get_peft_model(model, cfg)
    model.print_trainable_parameters()
    model.gradient_checkpointing_enable(gradient_checkpointing_kwargs={"use_reentrant": False})
    model.enable_input_require_grads()

    params = [p for p in model.parameters() if p.requires_grad]
    opt = torch.optim.AdamW(params, lr=a.lr, weight_decay=0.0)
    steps = math.ceil(len(data) * a.epochs / a.accum)
    sched = torch.optim.lr_scheduler.LambdaLR(
        opt, lambda s: min(1.0, (s + 1) / max(1, steps // 10)) * 0.5 * (1 + math.cos(math.pi * min(s, steps) / steps)))
    inner = model.base_model.model
    order = []
    for ep in range(math.ceil(a.epochs)):
        o = list(range(len(data)))
        random.shuffle(o)
        order += o
    order = order[: int(len(data) * a.epochs)]
    model.train()
    t0, run_loss, n = time.time(), 0.0, 0
    for i, idx in enumerate(order):
        p, ans = data[idx]
        ids = torch.tensor([p + ans], device="cuda")
        out = inner.model.language_model(input_ids=ids, use_cache=False)
        h = out.last_hidden_state[0, len(p) - 1 : len(p) + len(ans) - 1]
        logits = inner.lm_head(h).float()
        loss = torch.nn.functional.cross_entropy(logits, torch.tensor(ans, device="cuda"))
        lv = loss.item()
        if not math.isfinite(lv) or lv > 10:
            # A bad example or a numeric blow-up: drop it rather than wreck the run.
            print(f"skipped example {idx}: loss {lv}", flush=True)
            del out, h, logits, loss
        else:
            (loss / a.accum).backward()
            run_loss += lv
            n += 1
        # Hand memory back after every example: on a card shared with other apps,
        # a long example's cache left reserved pushes Windows into shared memory.
        torch.cuda.empty_cache()
        if (i + 1) % a.accum == 0 or i + 1 == len(order):
            gn = torch.nn.utils.clip_grad_norm_(params, 1.0)
            if not torch.isfinite(gn):
                print(f"skipped a step: grad norm {gn}", flush=True)
                opt.zero_grad(set_to_none=True)
                sched.step()
                continue
            opt.step()
            sched.step()
            opt.zero_grad(set_to_none=True)
            step = (i + 1 + a.accum - 1) // a.accum
            print(f"step {step}/{steps} loss {run_loss / max(n, 1):.4f} lr {sched.get_last_lr()[0]:.2e} "
                  f"{time.time() - t0:.0f}s mem {torch.cuda.max_memory_allocated() / 2**30:.1f}G", flush=True)
            run_loss, n = 0.0, 0
    model.save_pretrained(os.path.join(a.out, "lora"))

    # Merge: W += B @ A * scale, written into a copy of the original files.
    scale = cfg.lora_alpha / cfg.r
    deltas = {}
    for name, mod in model.named_modules():
        if hasattr(mod, "lora_A") and "default" in getattr(mod, "lora_A", {}):
            A = mod.lora_A["default"].weight.float()
            B = mod.lora_B["default"].weight.float()
            key = name.replace("base_model.model.", "", 1) + ".weight"
            deltas[key] = (B @ A * scale).cpu()
    del model, inner, opt
    torch.cuda.empty_cache()
    merged = os.path.join(a.out, "merged")
    os.makedirs(merged, exist_ok=True)
    for f in os.listdir(a.base):
        src = os.path.join(a.base, f)
        if os.path.isfile(src) and not f.endswith(".safetensors"):
            shutil.copy2(src, os.path.join(merged, f))
    used = set()
    for f in sorted(x for x in os.listdir(a.base) if x.endswith(".safetensors")):
        sd = load_file(os.path.join(a.base, f))
        for k in list(sd):
            if k in deltas:
                sd[k] = (sd[k].float() + deltas[k]).to(sd[k].dtype)
                used.add(k)
        save_file(sd, os.path.join(merged, f), metadata={"format": "pt"})
    missing = set(deltas) - used
    print(f"merged {len(used)} LoRA deltas; not found in the files: {len(missing)} {sorted(missing)[:5]}", flush=True)
    if missing:
        raise SystemExit("some LoRA weights had no tensor to merge into")


if __name__ == "__main__":
    main()
