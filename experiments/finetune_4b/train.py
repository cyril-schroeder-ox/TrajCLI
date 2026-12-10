"""Bounded, answer-only LoRA trial. Reads train/dev only, never test records."""
import argparse
import hashlib
import importlib.metadata
import json
import math
import os
from pathlib import Path
import shutil
import socket
import time


def rows(path):
    return [json.loads(line) for line in path.read_text().splitlines() if line.strip()]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--epochs", type=float, default=2)
    parser.add_argument("--checkpoint-steps", type=int, default=0)
    parser.add_argument("--initial-adapter", type=Path)
    parser.add_argument("--learning-rate", type=float, default=1e-4)
    parser.add_argument("--max-training-seconds", type=float, default=0)
    parser.add_argument("--early-stopping-patience", type=int, default=0)
    args = parser.parse_args()
    root = args.root.resolve()
    os.environ.setdefault("TOKENIZERS_PARALLELISM", "false")
    os.environ.setdefault("WANDB_DISABLED", "true")
    os.environ.setdefault("HF_HUB_OFFLINE", "1")
    import torch
    from datasets import Dataset
    from peft import LoraConfig, PeftModel
    from transformers import AutoModelForCausalLM, AutoTokenizer, TrainerCallback, EarlyStoppingCallback, set_seed
    from trl import SFTConfig, SFTTrainer
    assert torch.cuda.is_available(), "Training requires a Slurm GPU allocation"
    assert os.environ.get("SLURM_JOB_ID"), "Do not train on a login node"
    set_seed(6729)
    train = rows(root / "data/train.jsonl")
    dev = rows(root / "data/dev.jsonl")
    manifest = json.loads((root / "data/manifest.json").read_text())
    for name in ("train", "dev"):
        path = root / f"data/{name}.jsonl"
        assert hashlib.sha256(path.read_bytes()).hexdigest() == manifest["splits"][name]["sha256"]
    assert not (root / "data/test.jsonl").exists(), "Keep final holdout local, outside the training job"
    assert not {r["id"] for r in train} & {r["id"] for r in dev}
    base = root / "base"
    tokenizer = AutoTokenizer.from_pretrained(base, trust_remote_code=False)
    if tokenizer.pad_token is None:
        tokenizer.pad_token = tokenizer.eos_token
    tokenizer.padding_side = "right"
    lengths = []
    def dataset(records):
        output = []
        for row in records:
            prompt = tokenizer.apply_chat_template(row["prompt"], tokenize=False,
                                                   add_generation_prompt=True, enable_thinking=False)
            completion = row["completion"][0]["content"] + tokenizer.eos_token
            tokens = tokenizer(prompt + completion, add_special_tokens=False)["input_ids"]
            assert len(tokens) <= 6144, f"Would truncate {row['id']}: {len(tokens)} tokens"
            lengths.append(len(tokens))
            output.append(dict(prompt=prompt, completion=completion))
        return Dataset.from_list(output)
    training = dataset(train)
    validation = dataset(dev)
    model = AutoModelForCausalLM.from_pretrained(base, dtype=torch.bfloat16,
                                                attn_implementation="sdpa", trust_remote_code=False)
    model.config.use_cache = False
    lora = LoraConfig(r=16, lora_alpha=32, lora_dropout=.05, bias="none", task_type="CAUSAL_LM",
                      target_modules=["q_proj", "k_proj", "v_proj", "o_proj", "gate_proj", "up_proj", "down_proj"])
    if args.initial_adapter:
        initial = args.initial_adapter.resolve()
        initial_config = json.loads((initial/"adapter_config.json").read_text())
        assert initial_config['base_model_name_or_path']=='Qwen/Qwen3-4B'
        assert initial_config['revision']=='1cfa9a7208912126459214e8b04321603b3df60c'
        assert initial_config['r']==16 and initial_config['lora_alpha']==32
        model = PeftModel.from_pretrained(model, initial, is_trainable=True)
    class Finite(TrainerCallback):
        budget_hit = False
        def on_train_begin(self,args,state,control,**kwargs):
            self.started=time.monotonic()
        def on_step_end(self, args, state, control, **kwargs):
            if training_limit and time.monotonic()-self.started>=training_limit:
                self.budget_hit = True
                control.should_training_stop=True
                control.should_evaluate=True
                control.should_save=True
                print(json.dumps(dict(event='TRAINING_TIME_BUDGET',step=state.global_step)),flush=True)
            if getattr(args.eval_strategy,'value',args.eval_strategy)=='steps' and state.global_step>=state.max_steps:
                control.should_evaluate=True
                control.should_save=True
        def on_log(self, args, state, control, logs=None, **kwargs):
            for key in ("loss", "eval_loss", "grad_norm"):
                if key in (logs or {}):
                    assert math.isfinite(float(logs[key])), f"Non-finite {key}; stopping trial"
            print(json.dumps(dict(event="progress", step=state.global_step, metrics=logs,
                                  gpu_allocated_GiB=round(torch.cuda.memory_allocated()/2**30,3))), flush=True)
    training_limit=args.max_training_seconds
    config = SFTConfig(output_dir=str(root/"checkpoints"), num_train_epochs=args.epochs,
                       per_device_train_batch_size=1, per_device_eval_batch_size=1,
                       gradient_accumulation_steps=8, learning_rate=args.learning_rate, warmup_ratio=.05,
                       lr_scheduler_type="cosine", weight_decay=.01, max_grad_norm=1.,
                       max_length=6144, completion_only_loss=True, packing=False,
                       bf16=True, tf32=True, gradient_checkpointing=True,
                       gradient_checkpointing_kwargs={"use_reentrant":False},
                       optim="adamw_torch_fused", logging_steps=5,
                       eval_strategy="steps" if args.checkpoint_steps else "epoch",
                       save_strategy="steps" if args.checkpoint_steps else "epoch",
                       eval_steps=args.checkpoint_steps or None, save_steps=args.checkpoint_steps or 500,
                       save_total_limit=2,
                       load_best_model_at_end=True, metric_for_best_model="eval_loss", greater_is_better=False,
                       report_to="none", seed=6729, data_seed=6729, dataloader_num_workers=0,
                       dataset_num_proc=None, disable_tqdm=True)
    callbacks = [Finite()]
    if args.early_stopping_patience:
        assert args.early_stopping_patience > 0 and args.checkpoint_steps > 0
        callbacks.append(EarlyStoppingCallback(early_stopping_patience=args.early_stopping_patience))
    trainer = SFTTrainer(model=model, args=config, train_dataset=training, eval_dataset=validation,
                         processing_class=tokenizer, peft_config=None if args.initial_adapter else lora, callbacks=callbacks)
    sample = trainer.data_collator([trainer.train_dataset[0]])
    labelled = int((sample["labels"] != -100).sum())
    assert 5 <= labelled < 512 and labelled < int(sample["input_ids"].numel())/2, "Prompt tokens must not contribute to loss"
    parameters = sum(p.numel() for p in trainer.model.parameters())
    trainable = sum(p.numel() for p in trainer.model.parameters() if p.requires_grad)
    assert 0 < trainable < parameters*.05
    metadata = dict(job=os.environ["SLURM_JOB_ID"], node=socket.gethostname(), gpu=torch.cuda.get_device_name(0),
                    seed=6729, train_rows=len(train), dev_rows=len(dev), test_rows_available=False,
                    token_lengths=dict(min=min(lengths), max=max(lengths), mean=sum(lengths)/len(lengths)),
                    labelled_tokens_first_example=labelled, parameters=parameters, trainable_parameters=trainable,
                    packages={n:importlib.metadata.version(n) for n in ["torch","transformers","peft","trl","datasets","accelerate"]},
                    initialization=(dict(adapter=str(initial),sha256={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in initial.glob('*.safetensors')}) if args.initial_adapter else 'fresh LoRA on original base'),
                    hyperparameters=dict(epochs=args.epochs, rank=16, alpha=32, dropout=.05, learning_rate=args.learning_rate,
                                         microbatch=1, gradient_accumulation=8, max_length=6144,
                                         checkpoint_steps=args.checkpoint_steps,max_training_seconds=training_limit,
                                         early_stopping_patience=args.early_stopping_patience),
                    dataset_manifest=manifest)
    (root/"training-start.json").write_text(json.dumps(metadata,indent=2)+"\n")
    print(json.dumps(dict(event="training_start", **{k:metadata[k] for k in ["gpu","train_rows","dev_rows","trainable_parameters","token_lengths"]})),flush=True)
    torch.cuda.reset_peak_memory_stats()
    started=time.monotonic()
    metadata["baseline_dev"]=trainer.evaluate()
    result=trainer.train()
    metadata["training_metrics"]=result.metrics
    metadata["completed_optimizer_steps"]=trainer.state.global_step
    metadata["time_budget_reached"]=callbacks[0].budget_hit
    metadata["early_stopped"]=bool(trainer.state.global_step<trainer.state.max_steps and not callbacks[0].budget_hit)
    metadata["final_dev"]=trainer.evaluate()
    metadata["best_checkpoint"]=trainer.state.best_model_checkpoint
    metadata["elapsed_seconds"]=time.monotonic()-started
    metadata["peak_allocated_GiB"]=torch.cuda.max_memory_allocated()/2**30
    metadata["peak_reserved_GiB"]=torch.cuda.max_memory_reserved()/2**30
    adapter=root/"adapter"
    trainer.model.save_pretrained(adapter, safe_serialization=True)
    config_path=adapter/"adapter_config.json"
    value=json.loads(config_path.read_text());value["base_model_name_or_path"]="Qwen/Qwen3-4B";value["revision"]="1cfa9a7208912126459214e8b04321603b3df60c"
    config_path.write_text(json.dumps(value,indent=2)+"\n")
    metadata['adapter_sha256']={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in adapter.glob('*.safetensors')}
    metadata['status']='adapter_saved'
    (root/"training-result.json").write_text(json.dumps(metadata,indent=2,default=str)+"\n")
    # Merge the selected dev checkpoint for portable GGUF export, not another training pass.
    merged=trainer.model.merge_and_unload()
    merged.save_pretrained(root/"merged", safe_serialization=True, max_shard_size="4GB")
    tokenizer.save_pretrained(root/"merged")
    for destination in (adapter, root/"merged"):
        shutil.copy2(base/"LICENSE", destination/"LICENSE")
        (destination/"NOTICE").write_text("Derived from Qwen/Qwen3-4B, Apache-2.0.\nModified by supervised LoRA fine-tuning on original synthetic TrajCLI examples.\nBase revision: 1cfa9a7208912126459214e8b04321603b3df60c.\n")
    metadata['status']='complete'
    (root/"training-result.json").write_text(json.dumps(metadata,indent=2,default=str)+"\n")
    print(json.dumps(dict(event="TRAINING_COMPLETE", elapsed_seconds=metadata["elapsed_seconds"],
                          peak_allocated_GiB=metadata["peak_allocated_GiB"], final_dev=metadata["final_dev"])),flush=True)


if __name__ == "__main__":
    main()
