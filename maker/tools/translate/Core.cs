// The Mascaron maker: a photo in, a face out. See Maker.cs.
//
// Made by maker/tools/translate.py from the maker's Rust code (maker/core) by way of WebAssembly: don't change it here.
// It needs no native library, and gives the same bytes everywhere.
//
// Copyright 2026 The Mascaron authors. Apache License 2.0; see the notice in the readme for what it contains.
#nullable disable
#pragma warning disable
using System;
using System.IO;
using System.Runtime.InteropServices;

namespace Mascaron
{
static unsafe class Core
{
internal sealed class Stopped : Exception { }

const uint Page = 65536;

/// <summary>The maker's memory.</summary>
internal sealed class S : IDisposable
{
internal byte* m = null;
internal uint pages, room;
/*GLOBALS*/
internal S()
{
	grow(/*PAGES*/);
	using var data = typeof(Core).Assembly.GetManifestResourceStream("maker.bin");
	using var into = new UnmanagedMemoryStream(m + /*DATA_AT*/, data.Length, data.Length, FileAccess.Write);
	data.CopyTo(into);
}

internal uint grow(uint more)
{
	uint was = pages;
	if (more > 65535 - was) return uint.MaxValue;
	if (was + more > room)
	{
		uint next = Math.Max(was + more, Math.Min(was + was / 2, 65535));
		m = (byte*)Marshal.ReAllocHGlobal((IntPtr)m, (IntPtr)((long)next * Page));
		new Span<byte>(m + (long)room * Page, 0).Clear();
		for (uint i = room; i < next; i++) new Span<byte>(m + (long)i * Page, (int)Page).Clear();
		room = next;
	}
	pages = was + more;
	return was;
}

public void Dispose()
{
	Marshal.FreeHGlobal((IntPtr)m);
	m = null;
}
}

/// <summary>The answer: 1 if there is a face, the .masc file, and lines of text.</summary>
internal static (bool, byte[], string) Make(ReadOnlySpan<byte> photo, uint width, uint height, string options)
{
	try { return Run(photo, width, height, options); }
	catch (Exception e) when (e is Stopped || e is OutOfMemoryException) { return (false, Array.Empty<byte>(), "trouble=The maker couldn't work with this photo, or ran out of memory.\nforce=0"); }
}

static (bool, byte[], string) Run(ReadOnlySpan<byte> photo, uint width, uint height, string options)
{
	using var s = new S();
	var o = System.Text.Encoding.UTF8.GetBytes(options);
	uint a = /*MASCARON_ROOM*/(s, (uint)photo.Length);
	photo.CopyTo(new Span<byte>(s.m + a, photo.Length));
	uint b = /*MASCARON_ROOM*/(s, (uint)o.Length);
	o.CopyTo(new Span<byte>(s.m + b, o.Length));
	uint r = /*MASCARON_MAKE*/(s, a, (uint)photo.Length, width, height, b, (uint)o.Length);
	int size = (int)*(uint*)(s.m + r + 4), text = (int)*(uint*)(s.m + r + 8);
	return (*(uint*)(s.m + r) == 1, new Span<byte>(s.m + r + 12, size).ToArray(), System.Text.Encoding.UTF8.GetString(s.m + r + 12 + size, text));
}

static void stop() => throw new Stopped();
static void copy(byte* to, byte* from, uint n) => Buffer.MemoryCopy(from, to, n, n);
static void fill(byte* to, byte v, uint n)
{
	for (; n > 1 << 30; n -= 1 << 30, to += 1 << 30) new Span<byte>(to, 1 << 30).Fill(v);
	new Span<byte>(to, (int)n).Fill(v);
}
static uint bits32(float v) => *(uint*)&v;
static ulong bits64(double v) => *(ulong*)&v;
static float real32(uint v) => *(float*)&v;
static double real64(ulong v) => *(double*)&v;
static uint rotl32(uint v, uint n) => v << (int)n | v >> -(int)n;
static uint rotr32(uint v, uint n) => v >> (int)n | v << -(int)n;
static ulong rotl64(ulong v, ulong n) => v << (int)n | v >> -(int)n;
static ulong rotr64(ulong v, ulong n) => v >> (int)n | v << -(int)n;
static uint ones32(uint v)
{
	unchecked
	{
		v -= v >> 1 & 0x55555555u;
		v = (v & 0x33333333u) + (v >> 2 & 0x33333333u);
		return ((v + (v >> 4) & 0x0f0f0f0fu) * 0x01010101u) >> 24;
	}
}
static ulong ones64(ulong v) => ones32((uint)v) + ones32((uint)(v >> 32));
static uint clz32(uint v) { v |= v >> 1; v |= v >> 2; v |= v >> 4; v |= v >> 8; v |= v >> 16; return ones32(~v); }
static ulong clz64(ulong v) => v >> 32 != 0 ? clz32((uint)(v >> 32)) : 32 + clz32((uint)v);
static uint ctz32(uint v) => ones32(~v & unchecked(v - 1));
static ulong ctz64(ulong v) => ones64(~v & unchecked(v - 1));
static float minf(float a, float b) => Math.Min(a, b);
static float maxf(float a, float b) => Math.Max(a, b);
static double mind(double a, double b) => Math.Min(a, b);
static double maxd(double a, double b) => Math.Max(a, b);
static float copysignf(float v, float s) => real32(bits32(v) & 0x7fffffffu | bits32(s) & 0x80000000u);
static double copysign(double v, double s) => real64(bits64(v) & 0x7ffffffffffffffful | bits64(s) & 0x8000000000000000ul);
// numbers with a point to whole ones: what doesn't fit becomes the closest that does
static uint sat32s(double v) => v != v ? 0 : v <= -2147483648.0 ? 0x80000000u : v >= 2147483647.0 ? 0x7fffffffu : unchecked((uint)(int)v);
static uint sat32u(double v) => !(v > 0) ? 0 : v >= 4294967295.0 ? 0xffffffffu : (uint)v;
static ulong sat64s(double v) => v != v ? 0 : v <= -9223372036854775808.0 ? 0x8000000000000000ul : v >= 9223372036854775807.0 ? 0x7ffffffffffffffful : unchecked((ulong)(long)v);
static ulong sat64u(double v) => !(v > 0) ? 0 : v >= 18446744073709551615.0 ? 0xfffffffffffffffful : (ulong)v;

/*CODE*/
}
}
