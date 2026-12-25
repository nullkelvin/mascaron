package dev.mascaron.maker;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;

/** The maker as native code, from maker/c. Phones run it several times faster than the Java version. */
final class Core {
	private Core() { }

	static final class Stopped extends RuntimeException { }

	static { System.loadLibrary("mascaron_maker"); }

	private static native byte[] run(byte[] data, byte[] photo, int width, int height, byte[] options);

	/** One face at a time: each needs over a hundred megabytes. */
	static synchronized byte[] make(byte[] photo, int width, int height, byte[] options) {
		byte[] a = run(data(), photo, width, height, Arrays.copyOf(options, options.length + 1)); // with a 0 at the end
		if (a == null) throw new OutOfMemoryError("The maker ran out of memory");
		return a;
	}

	private static byte[] data() {
		try (InputStream in = Core.class.getResourceAsStream("maker.bin")) {
			ByteArrayOutputStream out = new ByteArrayOutputStream(1 << 22);
			byte[] b = new byte[1 << 16];
			for (int n; (n = in.read(b)) > 0; ) out.write(b, 0, n);
			return out.toByteArray();
		} catch (IOException e) { throw new IllegalStateException("maker.bin is missing", e); }
	}
}
