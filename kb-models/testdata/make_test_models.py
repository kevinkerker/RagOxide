"""Generates the small test models of kb-models (criterion C31).

Writes, next to this script, `models/<name>/model.onnx` and `models/<name>/tokenizer.json`
for four models. The graphs have the inputs and outputs of the real graphs but random
weights; they compute nothing meaningful, only a deterministic function of their input.

- `tiny-embedding`: inputs and outputs of EmbeddingGemma 2 (`input_ids`,
  `attention_mask`, the three required feature inputs `[n, 512]`, outputs
  `last_hidden_state` and `sentence_embedding` with 768 values, mean pooled and
  L2-normalised inside the graph). Its weights are stored as external data in
  `model.onnx_data` next to the graph, like the real model. Tokenizer: BPE with byte
  fallback and the special tokens of the Gemma tokenizer (`<pad>` 0, `<eos>` 1,
  `<bos>` 2, `<unk>` 3, `<mask>` 4), template `<bos> $A <eos>`.
- `tiny-embedding-broken`: the same graph with a token table of only 8 rows, so a run
  with any ordinary token fails inside ONNX Runtime. Uses the tokenizer of
  `tiny-embedding` (copied by the tests).
- `tiny-reranker`: inputs and output of bge-reranker-v2-m3 (`input_ids`,
  `attention_mask`, output `logits` `[batch, 1]`). The hidden states pass through
  `DynamicQuantizeLinear`, whose scale is computed over the whole batch, so like the real
  dynamically quantised file the score of a pair depends on the other pairs of a batch.
  Tokenizer: special tokens of XLM-RoBERTa (`<s>` 0, `<pad>` 1, `</s>` 2, `<unk>` 3),
  pair template `<s> $A </s> </s> $B </s>`.
- `tiny-reranker-bert`: a reranker with other characteristics (criterion C41): pad id 0,
  input `token_type_ids`, output `logits` with shape `[batch]`. Special tokens `[PAD]` 0,
  `[UNK]` 1, `[CLS]` 2, `[SEP]` 3, pair template `[CLS] $A [SEP] $B [SEP]`.

Run with Python 3.13 and the pinned versions below; the output is deterministic for a
fixed seed:

    pip install onnx==1.23.2 numpy==2.5.4 tokenizers==0.23.3
    python make_test_models.py
"""

import os
import shutil

import numpy as np
import onnx
from onnx import TensorProto, helper, numpy_helper
from tokenizers import Tokenizer, decoders, models, normalizers, pre_tokenizers, processors

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "models")
OPSET = 17
IR_VERSION = 9
HIDDEN = 16
EMBEDDING_DIM = 768
FEATURE_WIDTH = 512

# Characters and merges of the toy vocabularies. Everything else falls back to bytes.
CHARS = [chr(c) for c in range(0x21, 0x7F)] + list("äöüÄÖÜß§€–„“")
MERGES = [
    ("e", "r"), ("e", "n"), ("c", "h"), ("i", "e"), ("e", "i"), ("s", "t"), ("u", "n"),
    ("d", "e"), ("t", "e"), ("g", "e"), ("a", "n"), ("i", "n"), ("d", "ie"), ("s", "ch"),
    ("de", "r"), ("un", "d"), ("t", "i"), ("t", "l"), ("tl", "e"), ("ti", "tle"),
    ("t", "ex"), ("e", "x"), ("tex", "t"), ("q", "u"), ("qu", "er"), ("r", "e"),
]


def byte_tokens():
    return [f"<0x{b:02X}>" for b in range(256)]


def bpe_vocab(specials, space_symbol):
    vocab = {}
    for token in specials + byte_tokens() + [space_symbol] + CHARS:
        if token not in vocab:
            vocab[token] = len(vocab)
    merges = []
    pieces = [(space_symbol, "d"), (space_symbol, "s"), (space_symbol, "w")] + MERGES
    for left, right in pieces:
        for part in (left, right):
            if part not in vocab:
                vocab[part] = len(vocab)
        merged = left + right
        if merged not in vocab:
            vocab[merged] = len(vocab)
        merges.append((left, right))
    return vocab, merges


def embedding_tokenizer():
    specials = ["<pad>", "<eos>", "<bos>", "<unk>", "<mask>"]
    vocab, merges = bpe_vocab(specials, "▁")
    tok = Tokenizer(models.BPE(vocab, merges, unk_token="<unk>", fuse_unk=True, byte_fallback=True))
    tok.normalizer = normalizers.Replace(" ", "▁")
    tok.pre_tokenizer = pre_tokenizers.Split(" ", behavior="merged_with_previous")
    tok.add_special_tokens(specials)
    tok.post_processor = processors.TemplateProcessing(
        single="<bos> $A <eos>",
        pair="<bos> $A <eos> <bos>:1 $B:1 <eos>:1",
        special_tokens=[("<bos>", 2), ("<eos>", 1)],
    )
    tok.decoder = decoders.Sequence(
        [decoders.Replace("▁", " "), decoders.ByteFallback(), decoders.Fuse()]
    )
    return tok


def metaspace_tokenizer(specials, cls, sep, pair_type_b):
    vocab, merges = bpe_vocab(specials, "▁")
    unk = [s for s in specials if "unk" in s.lower()][0]
    tok = Tokenizer(models.BPE(vocab, merges, unk_token=unk, fuse_unk=True, byte_fallback=True))
    tok.pre_tokenizer = pre_tokenizers.Metaspace(replacement="▁", prepend_scheme="always", split=True)
    tok.add_special_tokens(specials)
    if cls == "<s>":
        pair = f"{cls} $A {sep} {sep} $B {sep}"
    else:
        pair = f"{cls} $A {sep} $B:{pair_type_b} {sep}:{pair_type_b}"
    tok.post_processor = processors.TemplateProcessing(
        single=f"{cls} $A {sep}",
        pair=pair,
        special_tokens=[(cls, vocab[cls]), (sep, vocab[sep])],
    )
    tok.decoder = decoders.Sequence(
        [decoders.Replace("▁", " "), decoders.ByteFallback(), decoders.Fuse(), decoders.Strip(" ", 1, 0)]
    )
    return tok


def const(name, array):
    return numpy_helper.from_array(array, name)


def positional_nodes(prefix):
    """Nodes that turn `maskf` [b, s] into sine features of the positions `<prefix>pos_sin`."""
    return [
        helper.make_node("CumSum", ["maskf", "axis1"], [prefix + "pos"]),
        helper.make_node("Unsqueeze", [prefix + "pos", "axes2"], [prefix + "pos3"]),
        helper.make_node("Mul", [prefix + "pos3", "freq"], [prefix + "pos_w"]),
        helper.make_node("Sin", [prefix + "pos_w"], [prefix + "pos_sin"]),
    ]


def mean_pool_nodes(source, target):
    return [
        helper.make_node("Unsqueeze", ["maskf", "axes2"], ["mask3"]),
        helper.make_node("Mul", [source, "mask3"], ["masked"]),
        helper.make_node("ReduceSum", ["masked", "axes1"], ["summed"], keepdims=0),
        helper.make_node("ReduceSum", ["maskf", "axes1"], ["count"], keepdims=1),
        helper.make_node("Div", ["summed", "count"], [target]),
    ]


def save(model, folder, external_data):
    os.makedirs(folder, exist_ok=True)
    path = os.path.join(folder, "model.onnx")
    data = os.path.join(folder, "model.onnx_data")
    if os.path.exists(data):
        os.remove(data)
    onnx.checker.check_model(model)
    if external_data:
        onnx.save_model(
            model,
            path,
            save_as_external_data=True,
            all_tensors_to_one_file=True,
            location="model.onnx_data",
            size_threshold=1024,
        )
    else:
        onnx.save_model(model, path)


def embedding_model(vocab_size, rng, table_rows=None):
    rows = table_rows if table_rows is not None else vocab_size
    inits = [
        const("table", rng.normal(0, 1, (rows, HIDDEN)).astype(np.float32)),
        const("freq", rng.uniform(0.01, 0.5, (HIDDEN,)).astype(np.float32)),
        const("proj", rng.normal(0, 0.3, (HIDDEN, EMBEDDING_DIM)).astype(np.float32)),
        const("axis1", np.array(1, dtype=np.int64)),
        const("axes1", np.array([1], dtype=np.int64)),
        const("axes2", np.array([2], dtype=np.int64)),
        const("zero", np.array(0.0, dtype=np.float32)),
    ]
    nodes = [
        helper.make_node("Gather", ["table", "input_ids"], ["tok"]),
        helper.make_node("Cast", ["attention_mask"], ["maskf"], to=TensorProto.FLOAT),
    ]
    nodes += positional_nodes("")
    nodes += [
        helper.make_node("Add", ["tok", "pos_sin"], ["h0"]),
        helper.make_node("Tanh", ["h0"], ["h"]),
        helper.make_node("MatMul", ["h", "proj"], ["last_hidden_state"]),
    ]
    nodes += mean_pool_nodes("last_hidden_state", "mean")
    # The feature inputs are required like in the real graph; empty tensors add 0.
    nodes += [
        helper.make_node("ReduceSum", ["image_features"], ["img_sum"], keepdims=0),
        helper.make_node("ReduceSum", ["video_features"], ["vid_sum"], keepdims=0),
        helper.make_node("ReduceSum", ["audio_features"], ["aud_sum"], keepdims=0),
        helper.make_node("Add", ["img_sum", "vid_sum"], ["feat_sum0"]),
        helper.make_node("Add", ["feat_sum0", "aud_sum"], ["feat_sum"]),
        helper.make_node("Mul", ["feat_sum", "zero"], ["feat_zero"]),
        helper.make_node("Add", ["mean", "feat_zero"], ["pooled"]),
        helper.make_node("ReduceL2", ["pooled"], ["norm"], axes=[1], keepdims=1),
        helper.make_node("Div", ["pooled", "norm"], ["sentence_embedding"]),
    ]
    inputs = [
        helper.make_tensor_value_info("input_ids", TensorProto.INT64, ["batch", "seq"]),
        helper.make_tensor_value_info("attention_mask", TensorProto.INT64, ["batch", "seq"]),
        helper.make_tensor_value_info("image_features", TensorProto.FLOAT, ["n_image", FEATURE_WIDTH]),
        helper.make_tensor_value_info("video_features", TensorProto.FLOAT, ["n_video", FEATURE_WIDTH]),
        helper.make_tensor_value_info("audio_features", TensorProto.FLOAT, ["n_audio", FEATURE_WIDTH]),
    ]
    outputs = [
        helper.make_tensor_value_info("last_hidden_state", TensorProto.FLOAT, ["batch", "seq", EMBEDDING_DIM]),
        helper.make_tensor_value_info("sentence_embedding", TensorProto.FLOAT, ["batch", EMBEDDING_DIM]),
    ]
    graph = helper.make_graph(nodes, "tiny_embedding", inputs, outputs, inits)
    return helper.make_model(graph, opset_imports=[helper.make_opsetid("", OPSET)], ir_version=IR_VERSION)


def reranker_model(vocab_size, rng, with_type_ids, flat_output):
    inits = [
        const("table", rng.normal(0, 1, (vocab_size, HIDDEN)).astype(np.float32)),
        const("freq", rng.uniform(0.01, 0.5, (HIDDEN,)).astype(np.float32)),
        const("head", rng.normal(0, 0.7, (HIDDEN, 1)).astype(np.float32)),
        const("bias", np.array([0.1], dtype=np.float32)),
        const("axis1", np.array(1, dtype=np.int64)),
        const("axes1", np.array([1], dtype=np.int64)),
        const("axes2", np.array([2], dtype=np.int64)),
    ]
    nodes = [
        helper.make_node("Gather", ["table", "input_ids"], ["tok"]),
        helper.make_node("Cast", ["attention_mask"], ["maskf"], to=TensorProto.FLOAT),
    ]
    nodes += positional_nodes("")
    if with_type_ids:
        inits.append(const("type_table", rng.normal(0, 1, (2, HIDDEN)).astype(np.float32)))
        nodes += [
            helper.make_node("Gather", ["type_table", "token_type_ids"], ["typ"]),
            helper.make_node("Add", ["tok", "typ"], ["tok_typed"]),
            helper.make_node("Add", ["tok_typed", "pos_sin"], ["h0"]),
        ]
    else:
        nodes.append(helper.make_node("Add", ["tok", "pos_sin"], ["h0"]))
    # Dynamic quantisation: the scale is taken over the whole batch.
    nodes += [
        helper.make_node("DynamicQuantizeLinear", ["h0"], ["q", "q_scale", "q_zero"]),
        helper.make_node("DequantizeLinear", ["q", "q_scale", "q_zero"], ["dq"]),
        helper.make_node("Tanh", ["dq"], ["h"]),
    ]
    nodes += mean_pool_nodes("h", "mean")
    nodes.append(helper.make_node("MatMul", ["mean", "head"], ["raw"]))
    if flat_output:
        nodes += [
            helper.make_node("Add", ["raw", "bias"], ["logits2"]),
            helper.make_node("Squeeze", ["logits2", "axes1"], ["logits"]),
        ]
        out_shape = ["batch"]
    else:
        nodes.append(helper.make_node("Add", ["raw", "bias"], ["logits"]))
        out_shape = ["batch", 1]
    inputs = [
        helper.make_tensor_value_info("input_ids", TensorProto.INT64, ["batch", "seq"]),
        helper.make_tensor_value_info("attention_mask", TensorProto.INT64, ["batch", "seq"]),
    ]
    if with_type_ids:
        inputs.append(helper.make_tensor_value_info("token_type_ids", TensorProto.INT64, ["batch", "seq"]))
    outputs = [helper.make_tensor_value_info("logits", TensorProto.FLOAT, out_shape)]
    graph = helper.make_graph(nodes, "tiny_reranker", inputs, outputs, inits)
    return helper.make_model(graph, opset_imports=[helper.make_opsetid("", OPSET)], ir_version=IR_VERSION)


def main():
    rng = np.random.default_rng(20261127)

    tok = embedding_tokenizer()
    folder = os.path.join(OUT, "tiny-embedding")
    save(embedding_model(tok.get_vocab_size(), rng), folder, external_data=True)
    tok.save(os.path.join(folder, "tokenizer.json"))

    broken = os.path.join(OUT, "tiny-embedding-broken")
    save(embedding_model(tok.get_vocab_size(), rng, table_rows=8), broken, external_data=False)

    tok = metaspace_tokenizer(["<s>", "<pad>", "</s>", "<unk>"], "<s>", "</s>", 0)
    folder = os.path.join(OUT, "tiny-reranker")
    save(reranker_model(tok.get_vocab_size(), rng, with_type_ids=False, flat_output=False), folder, external_data=False)
    tok.save(os.path.join(folder, "tokenizer.json"))

    tok = metaspace_tokenizer(["[PAD]", "[UNK]", "[CLS]", "[SEP]"], "[CLS]", "[SEP]", 1)
    folder = os.path.join(OUT, "tiny-reranker-bert")
    save(reranker_model(tok.get_vocab_size(), rng, with_type_ids=True, flat_output=True), folder, external_data=False)
    tok.save(os.path.join(folder, "tokenizer.json"))

    total = 0
    for root, _, files in os.walk(OUT):
        for name in files:
            total += os.path.getsize(os.path.join(root, name))
    print(f"test models: {total} bytes")


if __name__ == "__main__":
    if os.path.isdir(OUT):
        shutil.rmtree(OUT)
    main()
