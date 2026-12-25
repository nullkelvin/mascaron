@file:JvmName("Photos")

package dev.mascaron.maker

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ColorSpace
import android.graphics.ImageDecoder
import android.net.Uri
import android.os.Build
import java.nio.ByteBuffer

/**
 * Turns a photo from the gallery, the camera or a file into a face. Reads whatever Android can, HEIC too. Takes a few
 * seconds, so call it off the main thread:
 *
 *     val face = withContext(Dispatchers.Default) { uri.toFace(context, MakerOptions().eyes("blue")) }
 *     val player = Player(Face.read(face.masc))
 */
@JvmOverloads
@Throws(MakerException::class)
fun Uri.toFace(context: Context, options: MakerOptions = MakerOptions()): MadeFace {
    val photo = checkNotNull(context.contentResolver.openInputStream(this)) { "Can't open $this" }.use { it.readBytes() }
    val heic = photo.size > 12 && String(photo, 4, 4, Charsets.ISO_8859_1) == "ftyp"
    if (!heic) return Maker.make(photo, options)
    val picture = if (Build.VERSION.SDK_INT >= 28) {
        ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(photo))) { decoder, _, _ ->
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB))
        }
    } else {
        BitmapFactory.decodeByteArray(photo, 0, photo.size, BitmapFactory.Options().apply { inPreferredColorSpace = ColorSpace.get(ColorSpace.Named.SRGB) })
    }
    // what Android can't open either, the maker turns down with a message for people
    return picture?.toFace(options) ?: Maker.make(photo, options)
}

/** Turns a picture into a face. It must be upright. Takes a few seconds, so call it off the main thread. */
@JvmOverloads
@Throws(MakerException::class)
fun Bitmap.toFace(options: MakerOptions = MakerOptions()): MadeFace {
    val soft = if (config == Bitmap.Config.HARDWARE) copy(Bitmap.Config.ARGB_8888, false) else this
    val pixels = IntArray(width * height)
    soft.getPixels(pixels, 0, width, 0, 0, width, height)
    return Maker.makeFromPixels(pixels, width, height, options)
}
