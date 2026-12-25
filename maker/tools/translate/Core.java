// The Mascaron maker: a photo in, a face out. See Maker.java.
//
// Made by maker/tools/translate.py from the maker's Rust code (maker/core) by way of WebAssembly: don't change it here.
// It is plain Java, needs no native library, and gives the same bytes everywhere.
//
// Copyright 2026 The Mascaron authors. Apache License 2.0; see the notice in the readme for what it contains.
package dev.mascaron.maker;

import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;

final class Core {
	private Core() { }

	static final class Stopped extends RuntimeException { }

	private static final int PAGE = 65536, MIN = Integer.MIN_VALUE;
	private static final long LOW = Long.MIN_VALUE;

	/** The maker's memory: one array that grows ahead of what is asked for. */
	static final class S {
		byte[] m = new byte[/*PAGES*/ * PAGE];
		int pages = /*PAGES*/;
/*GLOBALS*/
		S() throws IOException {
			try (InputStream in = Core.class.getResourceAsStream("maker.bin")) {
				new DataInputStream(in).readFully(m, /*DATA_AT*/, /*DATA_SIZE*/);
			}
		}

		int grow(int more) {
			int was = pages;
			if (more < 0 || more > 32767 - was) return -1;
			pages += more;
			if (pages > m.length / PAGE) m = Arrays.copyOf(m, Math.min(32767, Math.max(pages, was + was / 2)) * PAGE);
			return was;
		}
	}

	private static void fill(byte[] m, int at, byte v, int n) { Arrays.fill(m, at, at + n, v); }

	private static double trunc(double v) { return v < 0 ? Math.ceil(v) : Math.floor(v); }

	// numbers with a point to whole ones without a sign: what doesn't fit becomes the closest that does
	private static int sat32u(double v) { return !(v > 0) ? 0 : v >= 4294967295.0 ? -1 : (int) (long) v; }

	private static long sat64u(double v) { return !(v > 0) ? 0 : v >= 18446744073709551615.0 ? -1 : v < 9223372036854775808.0 ? (long) v : (long) (v - 9223372036854775808.0) + LOW; }

	private static double real64u(long v) { return v >= 0 ? (double) v : (double) (v >>> 1 | v & 1) * 2; }

	private static float real32u(long v) { return v >= 0 ? (float) v : (float) (v >>> 1 | v & 1) * 2; }

	/** The answer: 1 if there is a face or 0, the size of the .masc file, the size of the text (4 bytes each); then the file and the text. */
	static byte[] make(byte[] photo, int width, int height, byte[] options) {
		S s;
		try { s = new S(); } catch (IOException e) { throw new IllegalStateException("maker.bin is missing", e); }
		int a = /*MASCARON_ROOM*/(s, photo.length);
		System.arraycopy(photo, 0, s.m, a, photo.length);
		int b = /*MASCARON_ROOM*/(s, options.length);
		System.arraycopy(options, 0, s.m, b, options.length);
		int r = /*MASCARON_MAKE*/(s, a, photo.length, width, height, b, options.length);
		return Arrays.copyOfRange(s.m, r, r + 12 + Bits.intAt(s.m, r + 4) + Bits.intAt(s.m, r + 8));
	}

/*CODE*/
}
