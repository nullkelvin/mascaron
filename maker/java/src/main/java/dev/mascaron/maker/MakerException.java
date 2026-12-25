package dev.mascaron.maker;

/** Why a photo can't be turned into a face, in words for whoever chose the photo. */
public final class MakerException extends Exception {
	private static final long serialVersionUID = 1;

	/** Whether the option {@code force} would make a face anyway. */
	public final boolean canForce;

	MakerException(String message, boolean canForce) {
		super(message);
		this.canForce = canForce;
	}
}
