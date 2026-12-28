# Lookups: game guides and football results on the on-device model

Can the on-device Qwen3.5-4B answer "look it up" questions (a football score from
last weekend, where something is in a game, a build guide) well, and does a light
fine-tune help? This folder holds the test set, the training set and the scripts.

## The sets

- **Test** (`make_scenarios.py` → `evals/lookups-web/`, `evals/lookups-closed/`): 31
  questions, the same in both folders, with web search on and off. 12 football results
  played 19-27 Dec 2026 (Premier League and Scottish Premiership, checked against
  ESPN's scoreboard), 6 about GTA VI (released 19 Nov 2026, after the model was made;
  checked against Wikipedia), 5 Divinity: Original Sin 2, 5 Pathfinder, 3 guides. Never
  trained on.
- **Training** (`make_train.py` → `evals/lookups-train/`): 96 other questions: other
  matches (1-14 Dec, La Liga, the Champions League), other facts about the same and
  other games, 8 other guides. No match, fact or guide of the test set.

## The pipeline

```bash
python evals/lookups/make_scenarios.py
python evals/lookups/make_train.py results_dec2026.txt      # ESPN scoreboard lines
# run a model (the 4B itself, or a bigger teacher) over the training set
yap.exe eval --scenarios evals/lookups-train --keys-from-yap --model local:<gguf> --ngl 999 --ctx 32768 --out runs
python evals/lookups/extract.py train.jsonl runs/<run>      # passing scenarios only, every call
python evals/lookups/train.py --base <Qwen3.5-4B HF dir> --data train.jsonl --out ft
python llama.cpp/convert_hf_to_gguf.py ft/merged --outtype bf16 --outfile ft.bf16.gguf
llama-quantize ft.bf16.gguf ft-Q4_K_M.gguf Q4_K_M
yap.exe eval --scenarios evals/lookups-web --keys-from-yap --model local:ft-Q4_K_M.gguf --ngl 999 --repeat 2
```

`extract.py` keeps each call exactly as Yap sent it (system prompt, tools, history,
tool results) with the model's answer, so the fine-tune learns Yap's own prompts; a
teacher's name in the system prompt is swapped for the 4B's. `train.py` is a LoRA
(rank 16, every linear layer of the language model) with the loss on the answer
tokens only, merged into a copy of the original safetensors so the MTP head and the
vision tower are kept as they were.

Results: see the run notes in the private repo.
