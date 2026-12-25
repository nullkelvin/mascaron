"""Turn MediaPipe's three face models into data/models.z, which the maker reads: a list of steps, and their numbers.

    pip install tflite numpy flatbuffers
    python maker/tools/pack_models.py <folder with the .tflite files>

The files come from the Python package mediapipe 0.10.21: modules/face_detection and modules/face_landmark. They are
Google's, under the Apache License 2.0. Nothing is trained or changed here: the numbers stay the 16-bit ones they are."""

import importlib
import struct
import sys
import zlib
from pathlib import Path

import numpy as np

T = lambda name: getattr(importlib.import_module("tflite." + name), name)
Model, Op = T("Model"), T("BuiltinOperator")
NAMES = {v: k for k, v in vars(Op).items() if isinstance(v, int)}
KINDS = ["CONV", "DEPTHWISE", "PRELU", "RELU", "ADD", "PAD", "MAX_POOL", "RESHAPE", "CONCAT", "RESIZE", "DEPTH_TO_SPACE", "SCALE", "MARKS_TO_MATRIX", "CROP", "MOVE_MARKS"]
FILES = ["face_detection_full_range_sparse", "face_detection_short_range", "face_landmark_with_attention"]


def options(op, name):
    o = T(name)()
    t = op.BuiltinOptions()
    o.Init(t.Bytes, t.Pos)
    return o


def flex(data):
    from flatbuffers import flexbuffers

    return flexbuffers.GetRoot(bytearray(data)).AsMap


def dense(tensor, raw):
    """Undo TensorFlow's storage of sparse weights: rows, columns and blocks."""
    s, shape = tensor.Sparsity(), list(tensor.ShapeAsNumpy())
    order, blocks = list(s.TraversalOrderAsNumpy()), list(s.BlockMapAsNumpy()) if s.BlockMapLength() else []
    size = lambda i: s.DimMetadata(i).DenseSize()
    rank = len(shape)
    dims = [(s.DimMetadata(i).Format(), s.DimMetadata(i)) for i in range(len(order))]

    def table(meta, which):
        kind = getattr(meta, f"Array{which}Type")()
        t = getattr(meta, f"Array{which}")()
        for n, name in ((1, "Int32Vector"), (2, "Uint16Vector"), (3, "Uint8Vector")):
            if kind == n:
                v = T(name)()
                v.Init(t.Bytes, t.Pos)
                return v.ValuesAsNumpy().astype(int)

    rows = [(d.DenseSize() if f == 0 else None, None if f == 0 else (table(d, "Segments"), table(d, "Indices"))) for f, d in dims]
    out, at = np.zeros(shape, raw.dtype), [0]
    size_of_block = {b: rows[rank + i][0] for i, b in enumerate(blocks)}

    def walk(level, where, index):
        if level == len(order):
            full = [0] * rank
            for i, v in zip(order, index):
                full[i if i < rank else blocks[i - rank]] += v * (size_of_block.get(i, 1) if i < rank else 1)
            out[tuple(full)] = raw[at[0]]
            at[0] += 1
            return
        n, sparse = rows[level]
        if sparse is None:
            for v in range(n):
                walk(level + 1, where * n + v, index + [v])
        else:
            for k in range(sparse[0][where], sparse[0][where + 1]):
                walk(level + 1, k, index + [sparse[1][k]])

    walk(0, 0, [])
    assert at[0] == len(raw), (at[0], len(raw))
    return out


def read(path):
    m = Model.GetRootAs(path.read_bytes(), 0)
    g = m.Subgraphs(0)
    shape = lambda i: [int(v) for v in g.Tensors(i).ShapeAsNumpy()] if g.Tensors(i).ShapeLength() else []
    constants, steps = {}, []

    def constant(i):
        if i in constants:
            return constants[i]
        t = g.Tensors(i)
        b = m.Buffers(t.Buffer())
        if not b.DataLength():
            return None
        raw = np.frombuffer(b.DataAsNumpy().tobytes(), {0: "<f4", 1: "<f2", 2: "<i4"}[t.Type()])
        constants[i] = dense(t, raw) if t.Sparsity() is not None else raw.reshape(shape(i))
        return constants[i]

    def same(size, filter, stride, kind):
        if kind != 0:  # VALID
            return 0
        return max((-(-size // stride) - 1) * stride + filter - size, 0) // 2

    for k in range(g.OperatorsLength()):
        o = g.Operators(k)
        code = m.OperatorCodes(o.OpcodeIndex())
        name = NAMES[max(code.BuiltinCode(), code.DeprecatedBuiltinCode())]
        if name == "CUSTOM":
            name = code.CustomCode().decode()
        i, out = [int(v) for v in o.InputsAsNumpy()], int(o.Outputs(0))
        if name in ("DEQUANTIZE", "DENSIFY"):
            constants[out] = constant(i[0])
            continue
        step = lambda kind, inputs, numbers=(), floats=(), weights=(): steps.append((kind, inputs, out, shape(out), [int(v) for v in numbers], [float(v) for v in floats], list(weights)))
        if name in ("CONV_2D", "DEPTHWISE_CONV_2D"):
            p = options(o, "Conv2DOptions" if name == "CONV_2D" else "DepthwiseConv2DOptions")
            w, b, s = constant(i[1]), constant(i[2]), shape(i[0])
            assert p.DilationHFactor() == p.DilationWFactor() == 1 and p.FusedActivationFunction() in (0, 1, 3)
            assert name == "CONV_2D" or p.DepthMultiplier() == 1
            _, fh, fw, _ = w.shape
            numbers = [fh, fw, p.StrideH(), p.StrideW(), same(s[1], fh, p.StrideH(), p.Padding()), same(s[2], fw, p.StrideW(), p.Padding()), p.FusedActivationFunction()]
            # for each number that comes in, the weights of all outputs side by side: that is the order they are used in
            step("CONV" if name == "CONV_2D" else "DEPTHWISE", i[:1], numbers, (), [w.transpose(1, 2, 3, 0) if name == "CONV_2D" else w[0], b])
        elif name == "PRELU":
            step(name, i[:1], (), (), [constant(i[1])])
        elif name == "RELU":
            step(name, i)
        elif name == "ADD":
            a = options(o, "AddOptions").FusedActivationFunction()
            assert a in (0, 1) and all(constant(v) is None for v in i) and shape(i[0]) == shape(i[1]), (a, i)
            step(name, i, [a])
        elif name == "PAD":
            p = constant(i[1])
            step(name, i[:1], p.ravel())
        elif name == "MAX_POOL_2D":
            p = options(o, "Pool2DOptions")
            s = shape(i[0])
            assert p.FusedActivationFunction() == 0
            step("MAX_POOL", i, [p.FilterHeight(), p.FilterWidth(), p.StrideH(), p.StrideW(), same(s[1], p.FilterHeight(), p.StrideH(), p.Padding()), same(s[2], p.FilterWidth(), p.StrideW(), p.Padding())])
        elif name == "RESHAPE":
            step(name, i[:1])
        elif name == "CONCATENATION":
            p = options(o, "ConcatenationOptions")
            assert p.Axis() in (1,) and p.FusedActivationFunction() == 0
            step("CONCAT", i)
        elif name == "RESIZE_BILINEAR":
            p = options(o, "ResizeBilinearOptions")
            step("RESIZE", i[:1], [p.AlignCorners(), p.HalfPixelCenters()])
        elif name == "DEPTH_TO_SPACE":
            step(name, i, [options(o, "DepthToSpaceOptions").BlockSize()])
        elif name == "MUL":
            assert constant(i[1]).size in (1, np.prod(shape(i[0]))) and options(o, "MulOptions").FusedActivationFunction() == 0
            step("SCALE", i[:1], (), (), [constant(i[1])])
        elif name == "Landmarks2TransformMatrix":
            q = flex(o.CustomOptionsAsNumpy().tobytes())
            pairs = [v.AsInt for v in q["subset_idxs"].AsTypedVector]
            get = lambda n: q[n].AsFloat
            step("MARKS_TO_MATRIX", i, [q["left_rotation_idx"].AsInt, q["right_rotation_idx"].AsInt, *pairs], [get("target_rotation_radians"), get("scale_x"), get("scale_y"), get("output_width"), get("output_height")])
        elif name == "TransformTensorBilinear":
            step("CROP", i)
        elif name == "TransformLandmarks":
            assert shape(out)[-1] == 2
            step("MOVE_MARKS", i)
        elif name == "STRIDED_SLICE":
            assert shape(i[0]) == shape(out)  # takes everything
            step("RESHAPE", i[:1])
        else:
            raise SystemExit(f"{path.name}: no idea what {name} is")
    # number the values that are really used from 0
    number, order = {}, []
    for v in [int(g.Inputs(0))] + [s[2] for s in steps]:
        number.setdefault(v, len(number))
    return steps, number, shape(int(g.Inputs(0))), [int(v) for v in g.OutputsAsNumpy()]


def main(folder):
    head, numbers = bytearray(struct.pack("<I", len(FILES))), []
    for f in FILES:
        steps, number, first, outs = read(next(Path(folder).rglob(f + ".tflite")))
        head += struct.pack("<4I", *first)
        head += struct.pack("<II", len(steps), len(outs)) + struct.pack(f"<{len(outs)}I", *(number[v] for v in outs))
        count = 0
        for kind, inputs, out, shape, ints, floats, weights in steps:
            shape = ([1] * 4 + shape)[-4:]
            head += struct.pack("<BBHHB", KINDS.index(kind), len(inputs), len(ints), len(floats), len(weights))
            head += struct.pack(f"<{len(inputs)}I4I", *(number[v] for v in inputs), *shape)
            head += struct.pack(f"<{len(ints)}i{len(floats)}f", *ints, *floats)
            for w in weights:
                assert w.dtype == np.float16, (f, kind, w.dtype)
                head += struct.pack("<I", w.size)
                numbers.append(w.ravel())
                count += w.size
        print(f"{f}: {len(steps)} steps, {count} numbers")
    v = np.concatenate(numbers).view("<u2")
    whole = struct.pack("<II", len(head), len(v)) + head + (v & 255).astype(np.uint8).tobytes() + (v >> 8).astype(np.uint8).tobytes()
    z = zlib.compressobj(9, zlib.DEFLATED, -15, 9)
    out = Path(__file__).parents[1] / "core" / "data" / "models.z"
    out.write_bytes(z.compress(whole) + z.flush())
    print(f"{out.name}: {len(whole)} bytes, {out.stat().st_size} packed")


main(sys.argv[1])
