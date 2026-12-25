package dev.mascaron.android

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.util.AttributeSet
import android.view.View
import dev.mascaron.Face
import dev.mascaron.Player
import java.nio.IntBuffer

/** An Android view that shows a face and keeps it moving. Load a face with show(). */
class MascaronView @JvmOverloads constructor(context: Context, attributes: AttributeSet? = null) : View(context, attributes) {
    /** Tell it what to do: express("smile"), mime("Hello!", "en"), enter("rain") ... */
    var player: Player? = null
        private set
    private val picture = Picture()
    private val smooth = Paint(Paint.FILTER_BITMAP_FLAG)
    private var last = 0L

    /** Loads a .masc file from the assets folder. */
    fun show(asset: String): Player = show(context.assets.open(asset).use { Face.load(it) })
    fun show(face: Face): Player = Player(face).also { player = it; last = 0; invalidate() }

    override fun onDraw(canvas: Canvas) {
        val p = player ?: return
        if (width == 0 || height == 0) return
        val now = System.nanoTime()
        p.step(if (last == 0L) 0.016 else minOf(0.05, (now - last) / 1e9))
        last = now
        canvas.drawBitmap(picture.of(p, width, height), 0f, 0f, smooth)
        postInvalidateOnAnimation()
    }
}

/** Keeps one bitmap and fills it with the face as it is now. */
class Picture {
    private var bitmap: Bitmap? = null
    private var pixels = IntArray(0)

    fun of(player: Player, width: Int, height: Int): Bitmap {
        val b = bitmap?.takeIf { it.width == width && it.height == height } ?: Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).also { bitmap = it; pixels = IntArray(width * height) }
        player.paint(width, height, pixels)
        for (i in pixels.indices) { val c = pixels[i]; pixels[i] = c and -0xff0100 or (c shr 16 and 0xff) or (c and 0xff shl 16) }   // Android keeps red where Java keeps blue
        b.copyPixelsFromBuffer(IntBuffer.wrap(pixels))
        return b
    }
}
