package com.kaiharimoto.neue.ai.reader

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome

internal const val GUIDE_ART_DESCRIPTION = "Guide cover artwork"

/** The registered cover plate. The caller owns sizing, navigation and the locked resting image. */
@Composable
internal expect fun GuideArt(poster: ImageBitmap, home: GuideHome, modifier: Modifier)
