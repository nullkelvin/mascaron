package dev.mascaron.compose

import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import dev.mascaron.Player
import dev.mascaron.android.Picture

/** Jetpack Compose: shows a face and keeps it moving. Keep the player with remember { Player(face) }. */
@Composable
fun MascaronFace(player: Player, modifier: Modifier = Modifier) {
    var frame by remember { mutableLongStateOf(0L) }
    val picture = remember { Picture() }
    LaunchedEffect(player) {
        var last = 0L
        while (true) withFrameNanos { now -> player.step(if (last == 0L) 0.016 else minOf(0.05, (now - last) / 1e9)); last = now; frame = now }
    }
    Canvas(modifier) {
        val w = size.width.toInt(); val h = size.height.toInt()
        if (frame >= 0 && w > 0 && h > 0) drawIntoCanvas { it.nativeCanvas.drawBitmap(picture.of(player, w, h), 0f, 0f, null) }
    }
}
