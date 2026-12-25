package dev.mascaron.maker;

import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.security.MessageDigest;
import java.util.List;

/** The shared check, see maker/test/expected.txt:   maker/check.sh java */
final class Check {
	private static List<String> expected;

	private static void same(String name, MadeFace face) throws Exception {
		StringBuilder sum = new StringBuilder(name + " ");
		for (byte b : MessageDigest.getInstance("SHA-256").digest(face.masc)) sum.append(String.format("%02x", b));
		is(expected.contains(sum.toString()), sum + " is not what is expected");
	}

	private static void is(boolean ok, String text) { if (!ok) throw new AssertionError(text); }

	public static void main(String[] args) throws Exception {
		Path home = Paths.get(args[0]);
		expected = Files.readAllLines(home.resolve("maker/test/expected.txt"));
		byte[] head = Files.readAllBytes(home.resolve("tests/head.jpg"));
		long began = System.nanoTime();
		MadeFace plain = Maker.make(head);
		long first = System.nanoTime() - began;
		is(plain.dots > 14000 && plain.height > 400, "dots and height");
		same("plain", plain);
		same("options", Maker.make(head, new MakerOptions().name("Ana").eyes("green").nose(-3).dots(8000).keepHair(true).keepExpression(true)));

		byte[] rgba = Files.readAllBytes(home.resolve("maker/test/head.rgba"));
		int[] pixels = new int[100 * 100];
		for (int i = 0; i < pixels.length; i++) pixels[i] = Bits.intAt(rgba, i * 4) & 0xff00ff00 | (rgba[i * 4] & 255) << 16 | rgba[i * 4 + 2] & 255;
		try {
			Maker.makeFromPixels(pixels, 100, 100, new MakerOptions());
			is(false, "should be too small");
		} catch (MakerException e) { is(e.canForce && e.getMessage().contains("pixels tall"), e.getMessage()); }
		MadeFace forced = Maker.makeFromPixels(pixels, 100, 100, new MakerOptions().force(true));
		is(forced.notes.size() == 1, "one note");
		same("pixels", forced);
		try {
			Maker.make(new byte[3]);
			is(false, "should be no photo");
		} catch (MakerException e) { is(!e.canForce, e.getMessage()); }
		System.out.printf("Java maker: same faces (the first took %.1f s)%n", first / 1e9);
	}
}
