"""Translate the maker's WebAssembly file into C, C# or Java, so that it needs no WebAssembly runtime there.

    python maker/tools/translate.py mascaron_maker.wasm c <folder>     (or csharp, java)

WebAssembly is close to these languages: numbers of four kinds, one block of memory, and jumps only out of blocks and back
to the start of loops. So each function becomes a function, and its stack of values becomes ordinary expressions. Only what
the maker's own file uses is supported. Everything is computed in the same steps with the same numbers, so the
faces are the same to the last byte."""

import re
import struct
import sys
from pathlib import Path

NUMERIC = {}
for first, names in {
    0x45: "i32.eqz i32.eq i32.ne i32.lt_s i32.lt_u i32.gt_s i32.gt_u i32.le_s i32.le_u i32.ge_s i32.ge_u i64.eqz i64.eq i64.ne i64.lt_s i64.lt_u i64.gt_s i64.gt_u i64.le_s i64.le_u i64.ge_s i64.ge_u "
    "f32.eq f32.ne f32.lt f32.gt f32.le f32.ge f64.eq f64.ne f64.lt f64.gt f64.le f64.ge i32.clz i32.ctz i32.popcnt i32.add i32.sub i32.mul i32.div_s i32.div_u i32.rem_s i32.rem_u i32.and i32.or i32.xor "
    "i32.shl i32.shr_s i32.shr_u i32.rotl i32.rotr i64.clz i64.ctz i64.popcnt i64.add i64.sub i64.mul i64.div_s i64.div_u i64.rem_s i64.rem_u i64.and i64.or i64.xor i64.shl i64.shr_s i64.shr_u i64.rotl i64.rotr "
    "f32.abs f32.neg f32.ceil f32.floor f32.trunc f32.nearest f32.sqrt f32.add f32.sub f32.mul f32.div f32.min f32.max f32.copysign f64.abs f64.neg f64.ceil f64.floor f64.trunc f64.nearest f64.sqrt "
    "f64.add f64.sub f64.mul f64.div f64.min f64.max f64.copysign i32.wrap_i64 i32.trunc_f32_s i32.trunc_f32_u i32.trunc_f64_s i32.trunc_f64_u i64.extend_i32_s i64.extend_i32_u i64.trunc_f32_s i64.trunc_f32_u "
    "i64.trunc_f64_s i64.trunc_f64_u f32.convert_i32_s f32.convert_i32_u f32.convert_i64_s f32.convert_i64_u f32.demote_f64 f64.convert_i32_s f64.convert_i32_u f64.convert_i64_s f64.convert_i64_u f64.promote_f32 "
    "i32.reinterpret_f32 i64.reinterpret_f64 f32.reinterpret_i32 f64.reinterpret_i64 i32.extend8_s i32.extend16_s i64.extend8_s i64.extend16_s i64.extend32_s",
}.items():  # fmt: skip
    NUMERIC.update({first + i: n for i, n in enumerate(names.split())})
LOADS = {0x28 + i: n for i, n in enumerate("i32.4 i64.8 f32.4 f64.8 i32.1s i32.1u i32.2s i32.2u i64.1s i64.1u i64.2s i64.2u i64.4s i64.4u".split())}
STORES = {0x36 + i: n for i, n in enumerate("i32.4 i64.8 f32.4 f64.8 i32.1 i32.2 i64.1 i64.2 i64.4".split())}
SATURATING = ["i32.f32_s", "i32.f32_u", "i32.f64_s", "i32.f64_u", "i64.f32_s", "i64.f32_u", "i64.f64_s", "i64.f64_u"]
KINDS = {0x7F: "i32", 0x7E: "i64", 0x7D: "f32", 0x7C: "f64"}


class Reader:
    def __init__(self, data):
        self.d, self.at = data, 0

    def byte(self):
        self.at += 1
        return self.d[self.at - 1]

    def u(self):
        v = shift = 0
        while True:
            b = self.byte()
            v |= (b & 127) << shift
            shift += 7
            if b < 128:
                return v

    def s(self):
        v = shift = 0
        while True:
            b = self.byte()
            v |= (b & 127) << shift
            shift += 7
            if b < 128:
                return v - (1 << shift) if b & 64 else v

    def take(self, n):
        self.at += n
        return self.d[self.at - n : self.at]

    def list(self, f):
        return [f() for _ in range(self.u())]


class Module:
    def __init__(self, data):
        r = Reader(data)
        assert r.take(8) == b"\0asm\1\0\0\0"
        self.exports, self.globals, self.table, self.data = {}, [], {}, []
        while r.at < len(data):
            kind, size = r.byte(), r.u()
            s = Reader(r.take(size))
            constant = lambda: self.constant(s)
            if kind == 1:
                self.types = s.list(lambda: (assert_eq(s.byte(), 0x60), s.list(lambda: KINDS[s.byte()]), s.list(lambda: KINDS[s.byte()]))[1:])
            elif kind == 2:
                assert s.u() == 0, "the maker must not need anything from outside"
            elif kind == 3:
                self.functions = s.list(s.u)
            elif kind == 5:
                assert s.u() == 1
                flags, self.pages = s.byte(), s.u()
                assert flags in (0, 1)
            elif kind == 6:
                self.globals = s.list(lambda: (KINDS[s.byte()], s.byte(), constant()))
            elif kind == 7:
                for _ in range(s.u()):
                    name = s.take(s.u()).decode()
                    self.exports[name] = (s.byte(), s.u())
            elif kind == 9:
                for _ in range(s.u()):
                    flags = s.u()
                    assert flags == 0
                    at = constant()
                    self.table.update({at + i: f for i, f in enumerate(s.list(s.u))})
            elif kind == 10:
                self.code = s.list(lambda: s.take(s.u()))
            elif kind == 11:
                for _ in range(s.u()):
                    assert s.u() == 0
                    at = constant()
                    self.data.append((at, s.take(s.u())))

    @staticmethod
    def constant(s):
        op, v = s.byte(), s.s()
        assert op in (0x41, 0x42) and s.byte() == 0x0B
        return v


def assert_eq(a, b):
    assert a == b


class Value:
    """An expression that isn't written down yet. `reads`: locals and globals it looks at; `loads`: whether it looks at memory."""

    def __init__(self, text, kind, reads=frozenset(), loads=False, yes=False, plain=False):
        self.text, self.kind, self.reads, self.loads, self.yes, self.plain = text, kind, reads, loads, yes, plain


class Block:
    def __init__(self, kind, label, height, gives, takes, start):
        self.kind, self.label, self.height, self.gives, self.takes, self.start, self.used = kind, label, height, gives, takes, start, False


class Function:
    def __init__(self, module, index, say):
        self.m, self.say, self.index = module, say, index
        params, results = module.types[module.functions[index]]
        assert len(results) < 2
        self.params, self.results = params, results
        r = self.r = Reader(module.code[index])
        self.locals = list(params)
        for _ in range(r.u()):
            n, k = r.u(), KINDS[r.byte()]
            self.locals += [k] * n
        self.stack, self.out, self.made, self.labels = [], [], [], 0
        self.body()

    # ---- writing
    def line(self, text):
        self.out.append(text)

    def fresh(self, kind):
        self.made.append(kind)
        return f"t{len(self.made) - 1}"

    def push(self, text, kind, *of, **more):
        reads = frozenset().union(*(v.reads for v in of)) if of else frozenset()
        self.stack.append(Value(text, kind, reads | more.pop("reads", frozenset()), more.pop("loads", False) or any(v.loads for v in of), **more))
        if len(text) > 300:
            self.keep(len(self.stack) - 1)

    def pop(self):
        return self.stack.pop()

    def text(self, v):
        return self.say.number(v.text) if v.yes else v.text

    def sure(self, v):
        """The value as a condition."""
        return v.text if v.yes else self.say.sure(v.text, v.kind)

    def keep(self, i):
        v = self.stack[i]
        if v.plain:
            return
        t = self.fresh(v.kind)
        self.line(f"{t} = {self.text(v)};")
        self.stack[i] = Value(t, v.kind, plain=True)

    def settle(self, which):
        for i, v in enumerate(self.stack):
            if which(v):
                self.keep(i)

    # ---- reading
    def body(self):
        self.blocks = [Block("function", 0, 0, [], [], 0)]
        dead = 0  # inside code that is never reached: how many blocks deep
        r = self.r
        while self.blocks:
            op = r.byte()
            if dead:
                dead = self.skip(op, dead)
            elif op in (0x02, 0x03, 0x04):
                t = r.s()
                takes, gives = self.m.types[t] if t >= 0 else ([], [KINDS[t & 127]] if t & 127 in KINDS else [])
                test = self.pop() if op == 0x04 else None
                self.settle(lambda v: True)
                self.labels += 1
                b = Block({2: "block", 3: "loop", 4: "if"}[op], self.labels, len(self.stack) - len(takes), [self.fresh(k) for k in gives], [], len(self.out))
                self.line("")
                if op == 0x04:
                    self.out[-1] = f"if ({self.sure(test)}) {{"
                b.takes = self.stack[b.height :]
                if op == 0x03:  # what a jump back to the start hands over needs a place of its own
                    b.takes = [Value(self.fresh(v.kind), v.kind, plain=True) for v in b.takes]
                    self.out[-1:] = [f"{to.text} = {self.text(v)};" for to, v in zip(b.takes, self.stack[b.height :])] + [""]
                    b.start = len(self.out) - 1
                    self.stack[b.height :] = b.takes
                self.blocks.append(b)
            elif op == 0x05:
                self.finish_arm()
                self.other_arm()
            elif op == 0x0B:
                self.finish_arm()
                self.end()
            else:
                dead = self.step(op)

    def give(self, places, values):
        """Hand values over to the variables of a block."""
        if len(places) > 1 and any(p in v.text for i, v in enumerate(values) for p in places[:i]):
            values = [Value(t, v.kind) for v in values if (t := self.fresh(v.kind)) and not self.line(f"{t} = {self.text(v)};")]
        return "".join(f"{p} = {self.text(v)}; " for p, v in zip(places, values) if p != v.text)

    def other_arm(self):
        b = self.blocks[-1]
        self.out.append("} else {")
        b.kind = "else"
        self.stack[b.height :] = b.takes

    def finish_arm(self):
        b = self.blocks[-1]
        if b.kind == "function":
            if self.results:
                self.line(f"return {self.text(self.pop())};")
        elif b.gives:
            self.line(self.give(b.gives, self.stack[-len(b.gives) :]))
        del self.stack[b.height :]

    def end(self):
        b = self.blocks.pop()
        if b.kind == "function":
            return
        if b.kind in ("if", "else"):
            if b.kind == "if" and b.gives:  # without another arm, what came in goes out
                self.out.append("} else {")
                self.out.append(self.give(b.gives, b.takes))
            self.line("}")
            if b.used:
                self.say.close(self, b.start, b.label, wrapped=True)
        elif b.kind == "loop":
            self.say.loop(self, b.start, b.label, b.used)
        elif b.used:
            self.say.close(self, b.start, b.label, wrapped=False)
        else:
            self.out[b.start] = "{"
            self.line("}")
        self.stack += [Value(v, self.made[int(v[1:])], plain=True) for v in b.gives]

    def skip(self, op, dead):
        r = self.r
        if op in (0x02, 0x03, 0x04):
            r.s()
            return dead + 1
        if op == 0x05 and dead == 1:
            self.other_arm()
            return 0
        if op == 0x0B:
            if dead == 1:
                del self.stack[self.blocks[-1].height :]
                self.end()
            return dead - 1
        if op in (0x0C, 0x0D, 0x10, 0x20, 0x21, 0x22, 0x23, 0x24, 0x3F, 0x40):
            r.u()
        elif op == 0x0E:
            r.list(r.u), r.u()
        elif op == 0x11 or 0x28 <= op <= 0x3E:
            r.u(), r.u()
        elif op in (0x41, 0x42):
            r.s()
        elif op in (0x43, 0x44):
            r.take(4 if op == 0x43 else 8)
        elif op == 0xFC:
            n = r.u()
            r.take({10: 2, 11: 1}.get(n, 0))
        return dead

    def places(self, depth):
        """The variables that a jump out of this many blocks has to fill."""
        b = self.blocks[-1 - depth]
        return [v.text for v in b.takes] if b.kind == "loop" else b.gives

    def jump(self, depth):
        b = self.blocks[-1 - depth]
        if b.kind == "function":
            return f"return {self.text(self.stack[-1])};" if self.results else "return;"
        b.used = True
        places = self.places(depth)
        return (self.give(places, self.stack[-len(places) :]) if places else "") + self.say.jump(b.kind == "loop", b.label)

    def step(self, op):
        """One instruction. Returns 1 if nothing after it is reached."""
        r, say = self.r, self.say
        if op == 0x00:
            self.line(say.stop())
            return 1
        if op == 0x01:
            return 0
        if op == 0x0C:
            self.line(say.leave(self.jump(r.u())))
            return 1
        if op == 0x0D:
            d, test = r.u(), self.pop()
            for i in range(len(self.places(d))):
                self.keep(len(self.stack) - 1 - i)
            if len(self.places(d)) > 1:
                self.settle(lambda v: True)
            jump = self.jump(d)
            self.line(f"if ({self.sure(test)}) {{ {jump} }}")
            return 0
        if op == 0x0E:
            ways, other, which = r.list(r.u), r.u(), self.pop()
            self.settle(lambda v: True)
            self.line(f"switch ({say.which(self.text(which))}) {{")
            by = {}
            for i, d in enumerate(ways):
                if d != other:
                    by.setdefault(d, []).append(i)
            for d, cases in by.items():
                self.line(" ".join(f"case {i}:" for i in cases) + " " + self.jump(d))
            self.line(f"default: {self.jump(other)}")
            self.line("}")
            return 1
        if op == 0x0F:
            self.line(say.leave(f"return {self.text(self.pop())};" if self.results else "return;"))
            return 1
        if op in (0x10, 0x11):
            if op == 0x10:
                f = r.u()
                params, results = self.m.types[self.m.functions[f]]
                before = None
            else:
                t, _ = r.u(), r.u()
                params, results = self.m.types[t]
                before = self.pop()
            args = [self.text(self.pop()) for _ in params][::-1]
            self.settle(lambda v: v.loads or any(x[0] == "g" for x in v.reads))
            call = say.call(f, args) if before is None else say.indirect(t, params, results, self.text(before), args)
            if results:
                v = self.fresh(results[0])
                self.line(f"{v} = {call};")
                self.stack.append(Value(v, results[0], plain=True))
            else:
                self.line(call + ";")
            say.after_call(self)
            return 0
        if op == 0x1A:
            self.pop()
        elif op == 0x1B:
            c, b, a = self.pop(), self.pop(), self.pop()
            self.push(f"({self.sure(c)} ? {self.text(a)} : {self.text(b)})", a.kind, a, b, c)
        elif op == 0x20:
            i = r.u()
            self.stack.append(Value(f"l{i}", self.locals[i], frozenset([f"l{i}"])))
        elif op in (0x21, 0x22):
            i, v = r.u(), self.pop()
            name = f"l{i}"
            self.settle(lambda s: name in s.reads)
            if v.text != name:
                self.line(f"{name} = {self.text(v)};")
            if op == 0x22:
                self.stack.append(Value(name, self.locals[i], frozenset([name])))
        elif op == 0x23:
            i = r.u()
            self.stack.append(Value(say.whole(i), self.m.globals[i][0], frozenset([f"g{i}"])))
        elif op == 0x24:
            i, v = r.u(), self.pop()
            self.settle(lambda s: f"g{i}" in s.reads)
            self.line(f"{say.whole(i)} = {self.text(v)};")
        elif op in LOADS:
            _, off = r.u(), r.u()
            kind, how = LOADS[op].split(".")
            a = self.pop()
            self.push(say.load(kind, how, self.text(a), off), kind, a, loads=True)
        elif op in STORES:
            _, off = r.u(), r.u()
            kind, how = STORES[op].split(".")
            v, a = self.pop(), self.pop()
            self.settle(lambda s: s.loads)
            self.line(say.store(kind, how, self.text(a), off, self.text(v)))
        elif op == 0x3F:
            r.u()
            self.push(say.pages(), "i32", loads=True)
        elif op == 0x40:
            r.u()
            v = self.pop()
            self.settle(lambda s: s.loads)
            t = self.fresh("i32")
            self.line(f"{t} = {say.grow(self.text(v))};")
            self.stack.append(Value(t, "i32", plain=True))
            say.after_call(self)
        elif op == 0x41:
            self.stack.append(Value(say.i32(r.s()), "i32", plain=True))
        elif op == 0x42:
            self.stack.append(Value(say.i64(r.s()), "i64", plain=True))
        elif op == 0x43:
            self.stack.append(Value(say.f32(struct.unpack("<f", b := r.take(4))[0], b), "f32", plain=True))
        elif op == 0x44:
            self.stack.append(Value(say.f64(struct.unpack("<d", b := r.take(8))[0], b), "f64", plain=True))
        elif op in NUMERIC:
            kind, name = NUMERIC[op].split(".")
            texts = say.ops[NUMERIC[op]]
            two = "{1}" in texts
            b = self.pop() if two else None
            a = self.pop()
            test = name in ("eqz", "eq", "ne", "lt", "gt", "le", "ge") or name[:3] in ("lt_", "gt_", "le_", "ge_")
            if name == "eqz" and a.yes:
                self.push(f"(!{a.text})", "i32", a, yes=True)
            else:
                self.push(texts.format(self.text(a), *([self.text(b)] if two else [])), "i32" if test else kind, *([a, b] if two else [a]), yes=test)
        elif op == 0xFC:
            n = r.u()
            if n < 8:
                kind, name = SATURATING[n].split(".")
                a = self.pop()
                self.push(say.saturate(kind, name, self.text(a)), kind, a)
            else:
                assert n in (10, 11), n
                r.take(2 if n == 10 else 1)
                c, b, a = (self.text(self.pop()) for _ in range(3))
                self.settle(lambda s: s.loads)
                self.line(say.copy(a, b, c) if n == 10 else say.fill(a, b, c))
        else:
            raise SystemExit(f"function {self.index}: no idea what instruction {op:#x} is")
        return 0


def spread(ops, **more):
    """Fill in a table of operations: {k} is the kind, for all kinds that the key names."""
    out = {}
    for keys, text in ops.items():
        for key in keys.split():
            kinds, name = key.split(".")
            for k in ("i32", "i64", "f32", "f64") if kinds == "*" else [kinds + "32", kinds + "64"] if kinds in "if" else [kinds]:
                out[f"{k}.{name}"] = text(k) if callable(text) else text
    return out


class C:
    kinds = {"i32": "u32", "i64": "u64", "f32": "float", "f64": "double"}
    ops = spread({
        "i.eqz": "({0} == 0)", "*.eq": "({0} == {1})", "*.ne": "({0} != {1})", "i.lt_u f.lt": "({0} < {1})", "i.gt_u f.gt": "({0} > {1})", "i.le_u f.le": "({0} <= {1})", "i.ge_u f.ge": "({0} >= {1})",
        "i.lt_s": lambda k: f"((s{k[1:]}){{0}} < (s{k[1:]}){{1}})", "i.gt_s": lambda k: f"((s{k[1:]}){{0}} > (s{k[1:]}){{1}})", "i.le_s": lambda k: f"((s{k[1:]}){{0}} <= (s{k[1:]}){{1}})", "i.ge_s": lambda k: f"((s{k[1:]}){{0}} >= (s{k[1:]}){{1}})",
        "*.add": "({0} + {1})", "*.sub": "({0} - {1})", "*.mul": "({0} * {1})", "f.div i.div_u": "({0} / {1})", "i.rem_u": "({0} % {1})",
        "i.div_s": lambda k: f"(u{k[1:]})((s{k[1:]}){{0}} / (s{k[1:]}){{1}})", "i.rem_s": lambda k: f"(u{k[1:]})((s{k[1:]}){{0}} % (s{k[1:]}){{1}})",
        "i.and": "({0} & {1})", "i.or": "({0} | {1})", "i.xor": "({0} ^ {1})", "i.shl": lambda k: f"({{0}} << ({{1}} & {int(k[1:]) - 1}))", "i.shr_u": lambda k: f"({{0}} >> ({{1}} & {int(k[1:]) - 1}))",
        "i.shr_s": lambda k: f"(u{k[1:]})((s{k[1:]}){{0}} >> ({{1}} & {int(k[1:]) - 1}))", "i.rotl": lambda k: f"rotl{k[1:]}({{0}}, {{1}})", "i.rotr": lambda k: f"rotr{k[1:]}({{0}}, {{1}})",
        "i.clz": lambda k: f"clz{k[1:]}({{0}})", "i.ctz": lambda k: f"ctz{k[1:]}({{0}})", "i.popcnt": lambda k: f"ones{k[1:]}({{0}})",
        "f32.abs": "fabsf({0})", "f64.abs": "fabs({0})", "f.neg": "(-{0})", "f32.ceil": "ceilf({0})", "f64.ceil": "ceil({0})", "f32.floor": "floorf({0})", "f64.floor": "floor({0})", "f32.trunc": "truncf({0})", "f64.trunc": "trunc({0})",
        "f32.nearest": "rintf({0})", "f64.nearest": "rint({0})", "f32.sqrt": "sqrtf({0})", "f64.sqrt": "sqrt({0})", "f32.copysign": "copysignf({0}, {1})", "f64.copysign": "copysign({0}, {1})",
        "f32.min": "minf({0}, {1})", "f32.max": "maxf({0}, {1})", "f64.min": "mind({0}, {1})", "f64.max": "maxd({0}, {1})",
        "i32.wrap_i64": "(u32){0}", "i64.extend_i32_s": "(u64)(s64)(s32){0}", "i64.extend_i32_u": "(u64){0}", "i32.trunc_f32_s i32.trunc_f64_s": "(u32)(s32){0}", "i32.trunc_f32_u i32.trunc_f64_u": "(u32){0}",
        "i64.trunc_f32_s i64.trunc_f64_s": "(u64)(s64){0}", "i64.trunc_f32_u i64.trunc_f64_u": "(u64){0}", "f32.convert_i32_s": "(float)(s32){0}", "f32.convert_i32_u f32.convert_i64_u f32.demote_f64": "(float){0}", "f32.convert_i64_s": "(float)(s64){0}",
        "f64.convert_i32_s": "(double)(s32){0}", "f64.convert_i32_u f64.convert_i64_u f64.promote_f32": "(double){0}", "f64.convert_i64_s": "(double)(s64){0}",
        "i32.reinterpret_f32": "bits32({0})", "i64.reinterpret_f64": "bits64({0})", "f32.reinterpret_i32": "real32({0})", "f64.reinterpret_i64": "real64({0})",
        "i.extend8_s": lambda k: f"(u{k[1:]})(s{k[1:]})(s8){{0}}", "i.extend16_s": lambda k: f"(u{k[1:]})(s{k[1:]})(s16){{0}}", "i64.extend32_s": "(u64)(s64)(s32){0}",
    })  # fmt: skip

    def __init__(self, module):
        self.m, self.void, self.first = module, "void", "S *s"
        self.growing = self.find_growing()

    def find_growing(self):
        """Functions that may ask for more memory, by themselves or through others. After those the memory may lie elsewhere."""
        calls, out = {}, set()
        for i, code in enumerate(self.m.code):
            calls[i] = set()
            say, me = self, i
            class Look:  # fmt: skip
                def __getattr__(self, name):
                    return getattr(say, name)
                def call(self, f, args):
                    calls[me].add(f)
                    return ""
                def indirect(self, *a):
                    calls[me].add(-1)
                    return ""
                def grow(self, n):
                    out.add(me)
                    return ""
                def after_call(self, f):
                    pass
            Function(self.m, i, Look())
        out.add(-1)
        while True:
            more = {i for i, c in calls.items() if i not in out and c & out}
            if not more:
                return out
            out |= more

    number = staticmethod(lambda t: f"{t}")
    sure = staticmethod(lambda t, kind: t)
    which = staticmethod(lambda t: t)
    stop = staticmethod(lambda: "stop(s);")
    leave = staticmethod(lambda t: t)
    jump = staticmethod(lambda loop, label: f"goto L{label};")
    i32 = staticmethod(lambda v: f"{v & 0xFFFFFFFF}u")
    i64 = staticmethod(lambda v: f"{v & 0xFFFFFFFFFFFFFFFF}ull")
    f32 = staticmethod(lambda v, b: f"real32(0x{b[::-1].hex()}u)" if v != v or v in (float("inf"), float("-inf")) else v.hex() + "f")
    f64 = staticmethod(lambda v, b: f"real64(0x{b[::-1].hex()}ull)" if v != v or v in (float("inf"), float("-inf")) else v.hex())
    whole = staticmethod(lambda i: f"s->g{i}")
    pages = staticmethod(lambda: "s->pages")
    grow = staticmethod(lambda n: f"grow(s, {n})")
    copy = staticmethod(lambda to, at, n: f"memmove(m + {to}, m + {at}, {n});")
    fill = staticmethod(lambda to, v, n: f"memset(m + {to}, (int){v}, {n});")
    saturate = staticmethod(lambda kind, name, a: f"sat{kind[1:]}{name[-1]}((double){a})")

    def load(self, kind, how, a, off):
        at = f"m + {a}" + (f" + {off}" if off else "")
        if kind[0] == "f" or how in ("4", "8"):
            return f"get{'f' if kind == 'f32' else 'd' if kind == 'f64' else kind[1:]}({at})"
        small = f"get{int(how[0]) * 8}({at})"
        return f"(u{kind[1:]})(s{kind[1:]})(s{int(how[0]) * 8}){small}" if how[1] == "s" else f"(u{kind[1:]}){small}"

    def store(self, kind, how, a, off, v):
        at = f"m + {a}" + (f" + {off}" if off else "")
        return f"put{'f' if kind == 'f32' else 'd' if kind == 'f64' else int(how) * 8}({at}, {v});"

    def call(self, f, args):
        self.called = f
        return f"f{f}({', '.join(['s', *args])})"

    def indirect(self, t, params, results, which, args):
        self.called = -1
        shape = f"{self.kinds[results[0]] if results else 'void'} (*)(S *{''.join(', ' + self.kinds[p] for p in params)})"
        return f"(({shape})table[{which}])({', '.join(['s', *args])})"

    def after_call(self, f):
        if getattr(self, "called", -1) in self.growing:
            f.line("m = s->m;")
        self.called = -1

    def close(self, f, start, label, wrapped):
        if not wrapped:
            f.out[start] = "{"
            f.line("}")
        f.line(f"L{label}:;")

    def loop(self, f, start, label, used):
        f.out[start] = (f"L{label}:; {{" if used else "{")
        f.line("}")

    def head(self, i):
        params, results = self.m.types[self.m.functions[i]]
        return f"static {self.kinds[results[0]] if results else self.void} f{i}({', '.join([self.first, *(f'{self.kinds[p]} l{k}' for k, p in enumerate(params))])})"

    memory = "u8 *m = s->m;"

    def function(self, i):
        f = Function(self.m, i, self)
        text = "\n".join(line for line in f.out if line)
        lines = [self.head(i) + " {"]
        names = [(k, f"l{n}") for n, k in list(enumerate(f.locals))[len(f.params) :]] + [(k, f"t{n}") for n, k in enumerate(f.made)]
        for kind in self.kinds:
            these = [n for k, n in names if k == kind and re.search(rf"\b{n}\b", text)]
            if these:
                lines.append(f"{self.kinds[kind]} " + ", ".join(f"{n} = 0" for n in these) + ";")
        if re.search(r"\bm\b", text):
            lines.append(self.memory)
        return "\n".join([*lines, text, self.finish(f), ""])

    def finish(self, f):
        return "return 0; }" if f.results and not f.out[-1].startswith("return") else "}"

    def frame(self, name, **fields):
        text = (Path(__file__).parent / "translate" / name).read_text(encoding="utf-8")
        for k, v in fields.items():
            text = text.replace(f"/*{k}*/", v)
        return text

    def names(self):
        return {name.upper(): f"f{i}" for name, (kind, i) in self.m.exports.items() if kind == 0}

    def only_data(self):
        assert len(self.m.data) == 1
        return self.m.data[0]

    def write(self, folder):
        m, parts = self.m, []
        n = len(m.code)
        parts.append("".join(f"QUIET {self.head(i)};\n" for i in range(n)))
        parts.append("typedef void (*Any)(void);\nstatic const Any table[] = {" + ", ".join(f"(Any)f{m.table[i]}" if i in m.table else "0" for i in range(max(m.table) + 1)) + "};\n")
        parts += [self.function(i) for i in range(n)]
        fields = {
            "GLOBALS": "".join(f"\t{self.kinds[k]} g{i};\n" for i, (k, _, _) in enumerate(m.globals)),
            "START": "".join(f"\ts->g{i} = {v};\n" for i, (_, _, v) in enumerate(m.globals)),
        }
        (folder / "mascaron_maker.c").write_text(self.frame("maker.c", PAGES=str(m.pages), CODE="\n".join(parts), **fields, **self.names()))
        # The maker's own data as text: five letters for four bytes, in pieces that every compiler takes.
        letters = "".join(chr(c) for c in range(35, 127) if chr(c) not in "\\?")[:85]
        two = [a + b for b in letters for a in letters]
        at, d = self.only_data()
        whole = d + bytes(-len(d) % 4)
        text = "".join(two[w % 7225] + two[w // 7225 % 7225] + letters[w // 52200625] for w in struct.unpack(f"<{len(whole) // 4}I", whole))
        text = "".join(f'"{text[i : i + 15000]}",\n' for i in range(0, len(text), 15000))
        (folder / "mascaron_maker_data.h").write_text(f"// The maker's own data, made by maker/tools/translate.py: five letters for four bytes.\n#define DATA_AT {at}\n#define DATA_SIZE {len(d)}\n#ifndef MASCARON_MAKER_DATA_OUTSIDE\nstatic const char *const data[] = {{\n{text}}};\n#endif\n")


class CSharp(C):
    kinds = {"i32": "uint", "i64": "ulong", "f32": "float", "f64": "double"}
    memory = "byte* m = s.m;"
    signed = {"32": "int", "64": "long"}
    ops = {
        k: re.sub(r"\bu(32|64)\b", lambda m: {"32": "uint", "64": "ulong"}[m[1]], re.sub(r"\bs(8|16|32|64)\b", lambda m: {"8": "sbyte", "16": "short", "32": "int", "64": "long"}[m[1]], v))
        for k, v in C.ops.items()
    }  # fmt: skip
    ops.update(spread({
        # a float times a float must be a float at once, also where a machine would rather use more digits
        "f32.add": "(float)({0} + {1})", "f32.sub": "(float)({0} - {1})", "f32.mul": "(float)({0} * {1})", "f32.div": "(float)({0} / {1})",
        "i64.shl": "({0} << (int){1})", "i64.shr_u": "({0} >> (int){1})", "i64.shr_s": "(ulong)((long){0} >> (int){1})", "i32.shl": "({0} << (int){1})", "i32.shr_u": "({0} >> (int){1})", "i32.shr_s": "(uint)((int){0} >> (int){1})",
        "f.abs": "Math.Abs({0})", "f64.ceil": "Math.Ceiling({0})", "f64.floor": "Math.Floor({0})", "f64.trunc": "Math.Truncate({0})", "f64.nearest": "Math.Round({0})", "f64.sqrt": "Math.Sqrt({0})",
        "f32.ceil": "(float)Math.Ceiling((double){0})", "f32.floor": "(float)Math.Floor((double){0})", "f32.trunc": "(float)Math.Truncate((double){0})", "f32.nearest": "(float)Math.Round((double){0})", "f32.sqrt": "(float)Math.Sqrt((double){0})",
        "f32.copysign": "copysignf({0}, {1})", "f64.copysign": "copysign({0}, {1})",
    }))  # fmt: skip

    def __init__(self, module):
        super().__init__(module)
        self.first, self.shapes = "S s", {}

    number = staticmethod(lambda t: f"({t} ? 1u : 0u)")
    sure = staticmethod(lambda t, kind: f"{t} != 0")
    stop = staticmethod(lambda: "stop();")
    i64 = staticmethod(lambda v: f"{v & 0xFFFFFFFFFFFFFFFF}ul")
    f32 = staticmethod(lambda v, b: f"real32(0x{b[::-1].hex()}u)" if v != v or abs(v) == float("inf") or b == b"\0\0\0\x80" else f"{v:.9g}f")
    f64 = staticmethod(lambda v, b: f"real64(0x{b[::-1].hex()}ul)" if v != v or abs(v) == float("inf") or b[:-1] == bytes(7) and b[7] == 128 else f"{v!r}d")
    whole = staticmethod(lambda i: f"s.g{i}")
    pages = staticmethod(lambda: "s.pages")
    grow = staticmethod(lambda n: f"s.grow({n})")
    copy = staticmethod(lambda to, at, n: f"copy(m + {to}, m + {at}, {n});")
    fill = staticmethod(lambda to, v, n: f"fill(m + {to}, (byte){v}, {n});")

    types = {"32": "uint", "64": "ulong", "f": "float", "d": "double", "8": "byte", "16": "ushort"}

    def load(self, kind, how, a, off):
        at = f"(m + {a}" + (f" + {off})" if off else ")")
        if kind[0] == "f" or how in ("4", "8"):
            return f"*({self.kinds[kind]}*){at}"
        small = {"1s": "sbyte", "1u": "byte", "2s": "short", "2u": "ushort", "4s": "int", "4u": "uint"}[how]
        return f"({self.kinds[kind]})*({small}*){at}"

    def store(self, kind, how, a, off, v):
        at = f"(m + {a}" + (f" + {off})" if off else ")")
        t = self.kinds[kind] if kind[0] == "f" or how == kind[1:] else {"1": "byte", "2": "ushort", "4": "uint", "8": "ulong"}[how]
        return f"*({t}*){at} = {'' if t == self.kinds[kind] else f'({t})'}{v};"

    def indirect(self, t, params, results, which, args):
        self.called = -1
        self.shapes[t] = (params, results)
        return f"to{t}({', '.join(['s', which, *args])})"

    def after_call(self, f):
        if getattr(self, "called", -1) in self.growing:
            f.line("m = s.m;")
        self.called = -1

    def finish(self, f):
        return "return 0; }}" if f.results and not f.out[-1].startswith("return") else "}}"

    def dispatch(self, t):
        """A call to a function that is only known by its number."""
        params, results = self.shapes[t]
        kind = self.kinds[results[0]] if results else "void"
        args = "".join(f", l{k}" for k in range(len(params)))
        cases = []
        for i, f in sorted(self.m.table.items()):
            if self.m.types[self.m.functions[f]] == self.m.types[t]:
                cases.append(f"case {i}: " + (f"return f{f}(s{args});" if results else f"f{f}(s{args}); return;"))
        return f"static {kind} to{t}({self.first}, {self.kinds['i32']} which{''.join(f', {self.kinds[p]} l{k}' for k, p in enumerate(params))}) {{\nswitch (which) {{\n" + "\n".join(cases) + f"\ndefault: {self.lost}\n}}\n}}\n"

    lost = "throw new Stopped();"

    def bodies(self):
        parts = [self.function(i).replace(" {\n", " { unchecked {\n", 1) for i in range(len(self.m.code))]
        return parts + [self.dispatch(t) for t in sorted(self.shapes)]

    def fields(self):
        g = enumerate(self.m.globals)
        return "".join(f"internal {self.kinds[k]} g{i} = {v};\n" for i, (k, _, v) in g)

    def write(self, folder):
        at, d = self.only_data()
        (folder / "Core.cs").write_text(self.frame("Core.cs", CODE="\n".join(self.bodies()), GLOBALS=self.fields(), PAGES=str(self.m.pages), DATA_AT=str(at), **self.names()))
        (folder / "maker.bin").write_bytes(d)


class Java(CSharp):
    kinds = {"i32": "int", "i64": "long", "f32": "float", "f64": "double"}
    memory = "byte[] m = s.m;"
    ops = spread({
        "i.eqz": "({0} == 0)", "*.eq": "({0} == {1})", "*.ne": "({0} != {1})", "i.lt_s f.lt": "({0} < {1})", "i.gt_s f.gt": "({0} > {1})", "i.le_s f.le": "({0} <= {1})", "i.ge_s f.ge": "({0} >= {1})",
        # numbers without a sign compare like those with one once the first bit is turned round
        "i32.lt_u": "({0} + MIN < {1} + MIN)", "i32.gt_u": "({0} + MIN > {1} + MIN)", "i32.le_u": "({0} + MIN <= {1} + MIN)", "i32.ge_u": "({0} + MIN >= {1} + MIN)",
        "i64.lt_u": "({0} + LOW < {1} + LOW)", "i64.gt_u": "({0} + LOW > {1} + LOW)", "i64.le_u": "({0} + LOW <= {1} + LOW)", "i64.ge_u": "({0} + LOW >= {1} + LOW)",
        "*.add": "({0} + {1})", "*.sub": "({0} - {1})", "*.mul": "({0} * {1})", "f.div i.div_s": "({0} / {1})", "i.rem_s": "({0} % {1})",
        "i32.div_u": "Integer.divideUnsigned({0}, {1})", "i32.rem_u": "Integer.remainderUnsigned({0}, {1})", "i64.div_u": "Long.divideUnsigned({0}, {1})", "i64.rem_u": "Long.remainderUnsigned({0}, {1})",
        "i.and": "({0} & {1})", "i.or": "({0} | {1})", "i.xor": "({0} ^ {1})", "i.shl": "({0} << {1})", "i.shr_u": "({0} >>> {1})", "i.shr_s": "({0} >> {1})",
        "i32.rotl": "Integer.rotateLeft({0}, {1})", "i32.rotr": "Integer.rotateRight({0}, {1})", "i64.rotl": "Long.rotateLeft({0}, (int) {1})", "i64.rotr": "Long.rotateRight({0}, (int) {1})",
        "i32.clz": "Integer.numberOfLeadingZeros({0})", "i32.ctz": "Integer.numberOfTrailingZeros({0})", "i32.popcnt": "Integer.bitCount({0})",
        "i64.clz": "(long) Long.numberOfLeadingZeros({0})", "i64.ctz": "(long) Long.numberOfTrailingZeros({0})", "i64.popcnt": "(long) Long.bitCount({0})",
        "f.abs": "Math.abs({0})", "f.neg": "(-{0})", "f64.ceil": "Math.ceil({0})", "f64.floor": "Math.floor({0})", "f64.trunc": "trunc({0})", "f64.nearest": "Math.rint({0})", "f64.sqrt": "Math.sqrt({0})",
        "f32.ceil": "(float) Math.ceil({0})", "f32.floor": "(float) Math.floor({0})", "f32.trunc": "(float) trunc({0})", "f32.nearest": "(float) Math.rint({0})", "f32.sqrt": "(float) Math.sqrt({0})",
        "f.copysign": "Math.copySign({0}, {1})", "f.min": "Math.min({0}, {1})", "f.max": "Math.max({0}, {1})",
        "i32.wrap_i64": "(int) {0}", "i64.extend_i32_s": "(long) {0}", "i64.extend_i32_u": "({0} & 0xffffffffL)", "i32.trunc_f32_s i32.trunc_f64_s": "(int) {0}", "i32.trunc_f32_u i32.trunc_f64_u": "(int) (long) {0}",
        "i64.trunc_f32_s i64.trunc_f64_s": "(long) {0}", "i64.trunc_f32_u i64.trunc_f64_u": "sat64u({0})", "f32.convert_i32_s f32.convert_i64_s f32.demote_f64": "(float) {0}", "f32.convert_i32_u": "(float) ({0} & 0xffffffffL)", "f32.convert_i64_u": "real32u({0})",
        "f64.convert_i32_s f64.convert_i64_s f64.promote_f32": "(double) {0}", "f64.convert_i32_u": "(double) ({0} & 0xffffffffL)", "f64.convert_i64_u": "real64u({0})",
        "i32.reinterpret_f32": "Float.floatToRawIntBits({0})", "i64.reinterpret_f64": "Double.doubleToRawLongBits({0})", "f32.reinterpret_i32": "Float.intBitsToFloat({0})", "f64.reinterpret_i64": "Double.longBitsToDouble({0})",
        "i32.extend8_s": "(int) (byte) {0}", "i32.extend16_s": "(int) (short) {0}", "i64.extend8_s": "(long) (byte) {0}", "i64.extend16_s": "(long) (short) {0}", "i64.extend32_s": "(long) (int) {0}",
    })  # fmt: skip

    number = staticmethod(lambda t: f"({t} ? 1 : 0)")
    stop = staticmethod(lambda: "if (true) throw new Stopped();")  # Java refuses code that is never reached, unless it hides behind an "if"
    leave = staticmethod(lambda t: f"if (true) {{ {t} }}")
    jump = staticmethod(lambda loop, label: f"{'continue' if loop else 'break'} L{label};")
    i32 = staticmethod(lambda v: f"{v}" if v >= 0 else f"({v})")
    i64 = staticmethod(lambda v: f"{v}L" if v >= 0 else f"({v}L)")
    f32 = staticmethod(lambda v, b: f"Float.intBitsToFloat(0x{b[::-1].hex()})" if v != v or abs(v) == float("inf") else f"{v:.9g}f" if v >= 0 and b[3] < 128 else f"({v:.9g}f)")
    f64 = staticmethod(lambda v, b: f"Double.longBitsToDouble(0x{b[::-1].hex()}L)" if v != v or abs(v) == float("inf") else f"{v!r}" if b[7] < 128 else f"({v!r})")
    copy = staticmethod(lambda to, at, n: f"System.arraycopy(m, {at}, m, {to}, {n});")
    fill = staticmethod(lambda to, v, n: f"fill(m, {to}, (byte) {v}, {n});")

    @staticmethod
    def saturate(kind, name, a):
        return {"i32_s": f"(int) {a}", "i32_u": f"sat32u({a})", "i64_s": f"(long) {a}", "i64_u": f"sat64u({a})"}[f"{kind}_{name[-1]}"]

    def load(self, kind, how, a, off):
        at = f"{a} + {off}" if off else a
        if kind[0] == "f" or how in ("4", "8"):
            return f"Bits.{self.kinds[kind]}At(m, {at})"
        got = {"1": f"m[{at}]", "2": f"Bits.shortAt(m, {at})", "4": f"Bits.intAt(m, {at})"}[how[0]]
        if how[1] == "s":
            return f"({self.kinds[kind]}) {got}"
        all_bits = {"1": "0xff", "2": "0xffff", "4": "0xffffffffL"}[how[0]] + ("L" if kind == "i64" and how[0] != "4" else "")
        return f"({got} & {all_bits})"

    def store(self, kind, how, a, off, v):
        at = f"{a} + {off}" if off else a
        if how == "1":
            return f"m[{at}] = (byte) {v};"
        t = self.kinds[kind] if kind[0] == "f" else {"2": "short", "4": "int", "8": "long"}[how]
        return f"Bits.put(m, {at}, {'' if t == self.kinds[kind] else f'({t}) '}{v});"

    def close(self, f, start, label, wrapped):
        if wrapped:
            f.out[start] = f"L{label}: " + f.out[start]
        else:
            f.out[start] = f"L{label}: {{"
            f.line("}")

    def loop(self, f, start, label, used):
        if used:
            f.out[start] = f"L{label}: while (true) {{"
            f.line(f"if (true) break L{label};")
            f.line("}")
        else:
            f.out[start] = "{"
            f.line("}")

    def finish(self, f):
        return ("return 0;\n" if f.results and not f.out[-1].startswith("return") else "") + "}"

    def bodies(self):
        return [self.function(i) for i in range(len(self.m.code))] + [self.dispatch(t) for t in sorted(self.shapes)]

    def fields(self):
        return "".join(f"{self.kinds[k]} g{i} = {v};\n" for i, (k, _, v) in enumerate(self.m.globals))

    def write(self, folder):
        at, d = self.only_data()
        (folder / "Core.java").write_text(self.frame("Core.java", CODE="\n".join(self.bodies()), GLOBALS=self.fields(), PAGES=str(self.m.pages), DATA_AT=str(at), DATA_SIZE=str(len(d)), **self.names()))
        (folder / "maker.bin").write_bytes(d)


if __name__ == "__main__":
    wasm, language, folder = sys.argv[1:]
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    module = Module(Path(wasm).read_bytes())
    {"c": C, "csharp": CSharp, "java": Java}[language](module).write(folder)
    print(f"{language}: {folder}")
