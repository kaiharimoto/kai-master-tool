package com.kaiharimoto.neue.ai

/** Opens an ephemeral, offline reader. The two pages share no account or app privileges. */
internal expect suspend fun presentGuideHome(html: String, finish: String?, tuner: Boolean)

/** What either page of a guide's window may do, said by the app beside what the page says of itself: what it carries, and no network. */
internal const val GUIDE_POLICY =
    "default-src 'none'; frame-src 'self' about:; img-src data: blob:; connect-src data: blob:; media-src data: blob:; " +
        "worker-src blob:; font-src data:; style-src 'unsafe-inline' data:; " +
        "script-src 'unsafe-inline' data: blob:; base-uri 'none'; form-action 'none'; webrtc 'block'"
