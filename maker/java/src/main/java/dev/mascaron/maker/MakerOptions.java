package dev.mascaron.maker;

/** What the face should be like. The usual values are right for most photos. */
public final class MakerOptions {
	private String name = "face", eyes;
	private int face = 1, nose, dots = 14000;
	private boolean keepHair, keepExpression, force;

	/** Name of the face. */
	public MakerOptions name(String name) { this.name = name; return this; }

	/** Which face, if the photo has several; 1 is the biggest. */
	public MakerOptions face(int face) { this.face = face; return this; }

	/** blue, green, brown, hazel, grey, amber, or a colour such as #3a7bd5. As in the photo if null. */
	public MakerOptions eyes(String eyes) { this.eyes = eyes; return this; }

	/** Size of the nose in small steps from -6 to 6. */
	public MakerOptions nose(int nose) { this.nose = nose; return this; }

	/** Roughly how many visible dots, from 4,000 to 60,000. Usually 14,000. */
	public MakerOptions dots(int dots) { this.dots = dots; return this; }

	/** Don't paint skin over hair that falls on the face. */
	public MakerOptions keepHair(boolean keep) { keepHair = keep; return this; }

	/** Keep the photo's expression as the resting face. */
	public MakerOptions keepExpression(boolean keep) { keepExpression = keep; return this; }

	/** Go on even if the photo doesn't look suitable. */
	public MakerOptions force(boolean force) { this.force = force; return this; }

	String lines() {
		return "name=" + (name == null ? "" : name.replace('\r', ' ').replace('\n', ' ')) + "\nface=" + face + "\nnose=" + nose + "\ndots=" + dots
				+ "\nkeep_hair=" + keepHair + "\nkeep_expression=" + keepExpression + "\nforce=" + force + (eyes == null ? "\n" : "\neyes=" + eyes + "\n");
	}
}
