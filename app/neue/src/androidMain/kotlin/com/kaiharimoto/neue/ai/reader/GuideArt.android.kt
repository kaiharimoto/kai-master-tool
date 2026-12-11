package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.Image
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome

/** The interactive HTML view carries the depth renderer on Android. */
@Composable
internal actual fun GuideArt(poster: ImageBitmap, home: GuideHome, modifier: Modifier) {
    Image(poster, GUIDE_ART_DESCRIPTION, modifier, contentScale = ContentScale.Fit)
}
