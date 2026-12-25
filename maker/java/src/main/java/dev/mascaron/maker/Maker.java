package dev.mascaron.maker;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Turns a portrait photo into an animated 3D face made of dots.
 *
 * <pre>{@code
 * MadeFace face = Maker.make(Files.readAllBytes(Paths.get("portrait.jpg")), new MakerOptions().eyes("blue"));
 * Files.write(Paths.get("ana.masc"), face.masc);
 * }</pre>
 *
 * With the player: {@code new Player(Face.read(face.masc))}. The same photo and options always give the same bytes.
 */
public final class Maker {
	private Maker() { }

	/** Turn a photo into a face. {@code photo}: the bytes of a JPEG, PNG or WebP file. Takes a few seconds, so do it in a thread of its own. */
	public static MadeFace make(byte[] photo) throws MakerException { return make(photo, new MakerOptions()); }

	/** The same with your own options. */
	public static MadeFace make(byte[] photo, MakerOptions options) throws MakerException { return run(photo, 0, 0, options); }

	/** The same for pixels: one number each, 0xAARRGGBB, row by row, upright and in sRGB. {@code BufferedImage.getRGB} and Android's {@code Bitmap.getPixels} give them like this. */
	public static MadeFace makeFromPixels(int[] argb, int width, int height, MakerOptions options) throws MakerException {
		if (width < 1 || height < 1 || (long) width * height != argb.length) throw new IllegalArgumentException("Pixels need width x height numbers");
		byte[] rgba = new byte[argb.length * 4];
		for (int i = 0, at = 0; i < argb.length; i++) {
			int c = argb[i];
			rgba[at++] = (byte) (c >> 16);
			rgba[at++] = (byte) (c >> 8);
			rgba[at++] = (byte) c;
			rgba[at++] = (byte) (c >> 24);
		}
		return run(rgba, width, height, options);
	}

	private static MadeFace run(byte[] photo, int width, int height, MakerOptions options) throws MakerException {
		byte[] a;
		try {
			a = Core.make(photo, width, height, options.lines().getBytes(StandardCharsets.UTF_8));
		} catch (Core.Stopped | OutOfMemoryError e) {
			throw new MakerException("The maker couldn't work with this photo, or ran out of memory.", false);
		}
		int size = Bits.intAt(a, 4), dots = 0, tall = 0;
		String trouble = "";
		boolean force = false;
		List<String> changes = new ArrayList<>(), notes = new ArrayList<>();
		for (String line : new String(a, 12 + size, Bits.intAt(a, 8), StandardCharsets.UTF_8).split("\n")) {
			int at = line.indexOf('=');
			if (at < 0) continue;
			String value = line.substring(at + 1);
			switch (line.substring(0, at)) {
				case "dots": dots = Integer.parseInt(value); break;
				case "height": tall = Integer.parseInt(value); break;
				case "change": changes.add(value); break;
				case "note": notes.add(value); break;
				case "trouble": trouble = value; break;
				case "force": force = value.equals("1"); break;
				default:
			}
		}
		if (Bits.intAt(a, 0) != 1) throw new MakerException(trouble, force);
		return new MadeFace(Arrays.copyOfRange(a, 12, 12 + size), dots, tall, changes, notes);
	}
}
