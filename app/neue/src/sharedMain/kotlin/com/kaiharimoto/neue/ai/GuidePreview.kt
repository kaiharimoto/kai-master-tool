package com.kaiharimoto.neue.ai

/** Opens an ephemeral, offline reader. The two pages share no account or app privileges. */
internal expect suspend fun presentGuideHome(html: String, finish: String?, tuner: Boolean)
