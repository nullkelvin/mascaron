package dev.mascaron.maker;

import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.nio.ByteOrder;

/** Numbers in a row of bytes, low byte first. The version for Java 9 and later, which reads them in one go. */
final class Bits {
	private Bits() { }

	private static VarHandle as(Class<?> kind) { return MethodHandles.byteArrayViewVarHandle(kind, ByteOrder.LITTLE_ENDIAN); }

	private static final VarHandle S = as(short[].class), I = as(int[].class), L = as(long[].class), F = as(float[].class), D = as(double[].class);

	static short shortAt(byte[] m, int at) { return (short) S.get(m, at); }
	static int intAt(byte[] m, int at) { return (int) I.get(m, at); }
	static long longAt(byte[] m, int at) { return (long) L.get(m, at); }
	static float floatAt(byte[] m, int at) { return (float) F.get(m, at); }
	static double doubleAt(byte[] m, int at) { return (double) D.get(m, at); }

	static void put(byte[] m, int at, short v) { S.set(m, at, v); }
	static void put(byte[] m, int at, int v) { I.set(m, at, v); }
	static void put(byte[] m, int at, long v) { L.set(m, at, v); }
	static void put(byte[] m, int at, float v) { F.set(m, at, v); }
	static void put(byte[] m, int at, double v) { D.set(m, at, v); }
}
