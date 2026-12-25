package com.kaiharimoto.mastertool.core.update

import com.kaiharimoto.mastertool.core.ai.wire.Unreachable
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.statement.HttpResponse
import io.ktor.http.isSuccess
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** A published release and the APK attached to it. */
data class Release(
    val versionName: String,
    val tagName: String,
    val notes: String,
    val apkUrl: String?,
    val apkSizeBytes: Long?,
    val htmlUrl: String,
    val isPreRelease: Boolean,
    /** Every file attached, for release tracks that ship something other than an APK. */
    val assets: List<ReleaseAsset> = emptyList(),
) {
    val hasApk: Boolean get() = apkUrl != null
}

/** One file attached to a release. */
data class ReleaseAsset(
    val name: String,
    val url: String,
    val sizeBytes: Long,
    /** `sha256:` and the file's sum, as GitHub worked it out when it was uploaded; null when it says none. */
    val digest: String? = null,
) {
    /** The file's SHA-256 in small letters, or null when nothing can tell whether what comes is what was published. */
    val sha256: String?
        get() = digest?.takeIf { it.startsWith("sha256:") }?.removePrefix("sha256:")?.lowercase()
            ?.takeIf { it.length == 64 && it.all { c -> c in '0'..'9' || c in 'a'..'f' } }

    /** What to say of a download whose SHA-256 is [sum], or null when it is the published file to the byte. */
    fun problem(sum: String): String? = when (sha256) {
        null -> "this release's file cannot be checked. Take it from its page"
        sum.lowercase() -> null
        else -> "what came is not the file that was published, so it was thrown away"
    }
}

/**
 * Reads the repository's releases from the public GitHub API.
 *
 * Unauthenticated, because the repository is public and the alternative is
 * shipping a token in the APK. That caps requests at 60/hour per IP, which is
 * far above what a manual "check for updates" button will ever use.
 */
class GitHubReleaseApi(
    private val client: HttpClient,
    private val owner: String = DEFAULT_OWNER,
    private val repo: String = DEFAULT_REPO,
    private val baseUrl: String = DEFAULT_BASE_URL,
) {

    suspend fun latestRelease(): Result<Release?> = runCatching {
        val response: HttpResponse = client.get("$baseUrl/repos/$owner/$repo/releases/latest") {
            header("Accept", "application/vnd.github+json")
            header("X-GitHub-Api-Version", "2022-11-28")
        }

        // 404 is the normal answer before the first release is published.
        if (response.status.value == 404) return@runCatching null
        if (!response.status.isSuccess()) {
            error("GitHub returned ${response.status}")
        }

        // Decoded off the caller's thread: an update check starts from the window's scope.
        withContext(Dispatchers.Default) { response.body<ReleaseDto>().toDomain() }
    }

    /**
     * The most recent releases of every tag shape, newest first, pre-releases
     * included.
     *
     * `/releases/latest` cannot serve a second release track: it answers with
     * the newest *non*-pre-release of any tag, which is the APK's by
     * construction (see `release-neue.yml`). A track that publishes as
     * pre-releases has to list and filter instead.
     */
    suspend fun releases(perPage: Int = 30): Result<List<Release>> = runCatching {
        val response: HttpResponse = client.get("$baseUrl/repos/$owner/$repo/releases?per_page=$perPage") {
            header("Accept", "application/vnd.github+json")
            header("X-GitHub-Api-Version", "2022-11-28")
        }
        if (response.status.value == 404) return@runCatching emptyList()
        if (!response.status.isSuccess()) {
            error("GitHub returned ${response.status}")
        }
        // Thirty releases with their notes, decoded off the caller's thread.
        withContext(Dispatchers.Default) { response.body<List<ReleaseDto>>().filterNot { it.draft }.map { it.toDomain() } }
    }

    /** The release tagged [tag], however many came after it; null when there is none, or it was taken down. */
    suspend fun release(tag: String): Result<Release?> = runCatching {
        val response: HttpResponse = client.get("$baseUrl/repos/$owner/$repo/releases/tags/$tag") {
            header("Accept", "application/vnd.github+json")
            header("X-GitHub-Api-Version", "2022-11-28")
        }
        if (response.status.value == 404) return@runCatching null
        if (!response.status.isSuccess()) error("GitHub returned ${response.status}")
        withContext(Dispatchers.Default) { response.body<ReleaseDto>().takeIf { !it.draft }?.toDomain() }
    }

    @Serializable
    private data class ReleaseDto(
        @SerialName("tag_name") val tagName: String = "",
        val name: String? = null,
        val body: String? = null,
        val draft: Boolean = false,
        val prerelease: Boolean = false,
        @SerialName("html_url") val htmlUrl: String = "",
        val assets: List<AssetDto> = emptyList(),
    ) {
        fun toDomain(): Release {
            val apk = assets.firstOrNull { it.name.endsWith(".apk", ignoreCase = true) }
            return Release(
                // Prefer the tag: release names are free text and often blank.
                versionName = tagName.removePrefix("v").removePrefix("V"),
                tagName = tagName,
                notes = body.orEmpty().trim(),
                apkUrl = apk?.browserDownloadUrl,
                apkSizeBytes = apk?.size,
                htmlUrl = htmlUrl,
                isPreRelease = prerelease,
                assets = assets.map { ReleaseAsset(it.name, it.browserDownloadUrl, it.size, it.digest) },
            )
        }
    }

    @Serializable
    private data class AssetDto(
        val name: String = "",
        @SerialName("browser_download_url") val browserDownloadUrl: String = "",
        val size: Long = 0,
        val digest: String? = null,
    )

    companion object {
        /** Why GitHub gave no answer, for the person who asked: never how the request says it (B1011). */
        fun said(why: Throwable): String = when {
            why is IllegalStateException && !why.message.isNullOrBlank() -> why.message!!
            Unreachable.isNetwork(why) -> Unreachable.say(DEFAULT_BASE_URL, why.message ?: why::class.simpleName, why::class.simpleName)
            else -> "GitHub's answer could not be read"
        }

        const val DEFAULT_OWNER = "kaiharimoto"

        /**
         * The repository the installed app asks for its updates.
         *
         * It was `kaihari-s-master-tool` until the rename. GitHub redirects the
         * API for a renamed repository, so shipped builds kept updating - but a
         * freed-up name is one anybody can register, and this is the endpoint
         * that hands a device an APK to install. It points at the real name.
         */
        const val DEFAULT_REPO = "kai-master-tool"
        const val DEFAULT_BASE_URL = "https://api.github.com"
    }
}
