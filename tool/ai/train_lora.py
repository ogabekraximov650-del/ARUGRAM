#!/usr/bin/env python3
"""Kichik modelga o'zbekcha suhbat ohangini LoRA bilan o'rgatish (CPU).

UZ: Actions'da GPU yo'q, shuning uchun eng kichik poydevor (SmolLM2-135M)
va LoRA ishlatiladi. Maqsad — "Salom" va qisqa suhbat ohangini o'rgatish;
qolganini keyin xotira + qayta o'qitish bilan o'rganadi.
EN: CPU LoRA fine-tune of a tiny base model on the Uzbek chat set.
"""

import json
import os
import time

import torch
from datasets import load_dataset
from peft import LoraConfig, get_peft_model
from transformers import (AutoModelForCausalLM, AutoTokenizer, DataCollatorForLanguageModeling,
                          TrainerCallback, TrainingArguments, Trainer)

BASE = os.environ.get("AI_BASE", "HuggingFaceTB/SmolLM2-135M")
EPOCHS = int(os.environ.get("AI_EPOCHS", "3"))
MAXLEN = int(os.environ.get("AI_MAXLEN", "192"))


class Report(TrainerCallback):
    def on_log(self, args, state, control, logs=None, **kw):
        if logs and ("loss" in logs):
            print(f"step {state.global_step}: loss={logs['loss']:.4f} "
                  f"lr={logs.get('learning_rate', 0):.2e}", flush=True)


def main():
    t0 = time.time()
    torch.set_num_threads(max(1, os.cpu_count() or 2))
    tok = AutoTokenizer.from_pretrained(BASE)
    if tok.pad_token is None:
        tok.pad_token = tok.eos_token
    model = AutoModelForCausalLM.from_pretrained(BASE, torch_dtype=torch.float32)
    model.config.use_cache = False
    cfg = LoraConfig(r=8, lora_alpha=16, lora_dropout=0.05, bias="none",
                     task_type="CAUSAL_LM",
                     target_modules=["q_proj", "k_proj", "v_proj", "o_proj"])
    model = get_peft_model(model, cfg)
    model.print_trainable_parameters()

    ds = load_dataset("json", data_files="tool/ai/data/uz.jsonl", split="train")

    def enc(row):
        out = tok(row["text"], truncation=True, max_length=MAXLEN,
                  padding="max_length")
        out["labels"] = out["input_ids"].copy()
        return out

    ds = ds.map(enc, remove_columns=ds.column_names)
    print(f"misollar: {len(ds)}, maxlen={MAXLEN}")

    args = TrainingArguments(
        output_dir="tool/ai/out", num_train_epochs=EPOCHS,
        per_device_train_batch_size=4, gradient_accumulation_steps=2,
        learning_rate=1e-3, logging_steps=5, save_strategy="no",
        report_to=[], use_cpu=True, dataloader_num_workers=0,
        warmup_steps=10,
    )
    tr = Trainer(model=model, args=args, train_dataset=ds,
                 data_collator=DataCollatorForLanguageModeling(tok, mlm=False),
                 callbacks=[Report()])
    tr.train()
    model.save_pretrained("tool/ai/adapter")
    tok.save_pretrained("tool/ai/adapter")
    print(f"adapter saqlandi; jami {int(time.time() - t0)} s")

    # Namuna: o'rgatilgan model qanday javob beradi
    model.eval()
    for q in ("Salom", "Ismingiz nima?", "Rahmat"):
        prompt = f"### Savol:\n{q}\n\n### Javob:\n"
        ids = tok(prompt, return_tensors="pt")
        with torch.no_grad():
            out = model.generate(**ids, max_new_tokens=40, do_sample=False,
                                 pad_token_id=tok.pad_token_id)
        print(f"\n>> {q}\n{tok.decode(out[0][ids['input_ids'].shape[1]:], skip_special_tokens=True)}")


if __name__ == "__main__":
    main()
