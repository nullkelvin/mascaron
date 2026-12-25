package dev.mascaron.maker;

import java.util.Collections;
import java.util.List;

/** A finished face. */
public final class MadeFace {
	/** The bytes of a .masc file: save them, or hand them to {@code Face.read} of the player. */
	public final byte[] masc;
	/** How many dots there are. */
	public final int dots;
	/** Height of the face in the photo, in pixels. 300 or more looks best. */
	public final int height;
	/** What was done to the photo, such as "took out the smile". */
	public final List<String> changes;
	/** What could be better, for whoever chose the photo. */
	public final List<String> notes;

	MadeFace(byte[] masc, int dots, int height, List<String> changes, List<String> notes) {
		this.masc = masc;
		this.dots = dots;
		this.height = height;
		this.changes = Collections.unmodifiableList(changes);
		this.notes = Collections.unmodifiableList(notes);
	}
}
