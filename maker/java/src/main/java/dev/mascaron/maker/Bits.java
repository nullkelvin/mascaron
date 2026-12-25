package dev.mascaron.maker;

/** Numbers in a row of bytes, low byte first. Java 9 and later use the faster version in src/main/java9. */
final class Bits {
	private Bits() { }

	static short shortAt(byte[] m, int at) { return (short) (m[at] & 255 | m[at + 1] << 8); }
	static int intAt(byte[] m, int at) { return m[at] & 255 | (m[at + 1] & 255) << 8 | (m[at + 2] & 255) << 16 | m[at + 3] << 24; }
	static long longAt(byte[] m, int at) { return intAt(m, at) & 0xffffffffL | (long) intAt(m, at + 4) << 32; }
	static float floatAt(byte[] m, int at) { return Float.intBitsToFloat(intAt(m, at)); }
	static double doubleAt(byte[] m, int at) { return Double.longBitsToDouble(longAt(m, at)); }

	static void put(byte[] m, int at, short v) {
		m[at + 1] = (byte) (v >> 8);
		m[at] = (byte) v;
	}

	static void put(byte[] m, int at, int v) {
		m[at + 3] = (byte) (v >> 24);
		m[at + 2] = (byte) (v >> 16);
		m[at + 1] = (byte) (v >> 8);
		m[at] = (byte) v;
	}

	static void put(byte[] m, int at, long v) {
		put(m, at + 4, (int) (v >> 32));
		put(m, at, (int) v);
	}

	static void put(byte[] m, int at, float v) { put(m, at, Float.floatToRawIntBits(v)); }
	static void put(byte[] m, int at, double v) { put(m, at, Double.doubleToRawLongBits(v)); }
}
