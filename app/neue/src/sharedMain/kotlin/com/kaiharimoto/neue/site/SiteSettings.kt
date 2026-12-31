package com.kaiharimoto.neue.site

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.site.SitePublish
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Form
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.whileWanted

/**
 * Settings › Your site (2026-12, `NEUE.md` §4φ): where the guide goes up (a GitHub repository and its branch), the token
 * that may write there, and the guide that is up, with Update and Take down. Putting a guide up is the reader's Publish.
 */
@Composable
fun SiteSection(site: SitePublisher, row: @Composable (label: String, help: String, onToggle: (() -> Unit)?, control: @Composable () -> Unit) -> Unit) {
    val state = site.state
    LaunchedEffect(state) { site.refresh() }

    row(
        "Your site",
        "One guide at a time on your own site, such as labrynth.info: the reader's Publish puts the guide you choose there, in " +
            "place of the one before. Nothing goes up, changes or comes down but by your click, and never your notes or Heavy " +
            "Swarm's chapters.",
        null,
    ) {
        Words(
            when {
                state.deck.isNotBlank() && site.orphan -> "“${state.title}” is up at ${SitePublish.shownAt(state)}, though its deck is deleted."
                state.deck.isNotBlank() -> "“${state.title}” is up at ${SitePublish.shownAt(state)}."
                state.repo.isNotBlank() -> "Nothing of yours is up at ${SitePublish.shownAt(state)}."
                site.unread -> site.problem.orEmpty()
                else -> "Not set up."
            },
        )
    }

    var repo by remember(state.repo) { mutableStateOf(state.repo) }
    var branch by remember(state.branch) { mutableStateOf(state.branch) }
    val keep = { site.setRepo(repo, branch) }
    row(
        "Repository",
        "The GitHub repository your host builds the site from, as owner/name, and its branch. The app writes one file there, " +
            "index.html; the rest of the repository is yours.",
        null,
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Field(repo, { repo = it.take(160) }, Modifier.widthIn(min = 180.dp, max = 280.dp), placeholder = "owner/name", dense = true,
                    onSubmit = keep, onFocusChange = { if (!it) keep() })
                Field(branch, { branch = it.take(120) }, Modifier.widthIn(min = 72.dp, max = 120.dp), placeholder = "main", dense = true,
                    onSubmit = keep, onFocusChange = { if (!it) keep() })
            }
            val typedProblem = if (repo.isBlank()) null else SitePublish.repoProblem(SitePublish.repoOf(repo)) ?: SitePublish.branchProblem(branch.trim())
            typedProblem?.let { Words(it, medium = true) }
        }
    }

    var token by remember { mutableStateOf("") }
    row(
        "Token",
        "A fine-grained GitHub token for that one repository, with Contents: read and write and nothing else. It is kept " +
            "with the app's secrets on this device: never synced, never in a backup.",
        null,
    ) {
        // Beside the row's words there is not always room for all three: Make one had no width (B955).
        FlowRow(itemVerticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            val save = { if (site.setToken(token)) token = "" }
            Field(token, { token = it.trim().take(400) }, Modifier.widthIn(min = 160.dp, max = 240.dp),
                placeholder = if (site.hasToken) "Saved · type to change" else "None yet", secret = true, dense = true, onSubmit = save)
            Action("Save", save, enabled = token.isNotEmpty(), reason = "Type a token first")
            if (site.hasToken && token.isEmpty()) Action("Remove", { site.setToken("") })
            if (!site.hasToken) Action("Make one", { Platform.browse(SitePublish.TOKEN_PAGE) }, goes = true)
        }
    }

    val busy = site.working
    row(
        "The guide that is up",
        when {
            busy != null -> busy
            site.problem != null && state.repo.isNotBlank() -> site.problem!!
            state.deck.isBlank() -> "Open a deck's guide in the reader and press Publish to put it up."
            site.orphan -> "Its deck is deleted, so it can no longer be updated. Take down puts the placeholder back."
            site.behind -> "The guide has changed since it went up. Update puts it up as it is now."
            else -> site.said ?: "Up as it is in the reader."
        },
        null,
    ) {
        Row(Modifier.flushStart(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (state.deck.isNotBlank()) {
                // Update in Medium while the guide has changed since it went up: the one to press.
                if (!site.orphan) Action("Update", { site.publish(state.deck) }, primary = site.behind,
                    enabled = site.ready && busy == null, reason = site.problem ?: busy)
                Action("Take down", site::takeDown, primary = site.orphan, enabled = site.ready && busy == null, reason = site.problem ?: busy)
            }
            if (state.address.isNotBlank()) Action("Open", { Platform.browse(state.address) }, goes = true)
        }
    }
}

/**
 * The person's yes before a guide goes up (`SitePublisher.asking`): where, in place of what, what goes and what stays. Open
 * from the reader's Publish alone.
 */
@Composable
fun SitePublishDialog(site: SitePublisher) {
    val deckId = site.asking ?: return
    val state = site.state
    val book by produceState<GuideBook?>(null, deckId) { value = site.book(deckId) }
    val review by produceState<String?>(null, deckId, book) {
        value = book?.let { whileWanted { site.reviewSummary(deckId, it) }.getOrDefault("Review status unavailable.") }
    }
    // What is in the repository that the app did not write, named before the person says yes (the coordinator's condition 3).
    LaunchedEffect(deckId) { site.checkForeign() }
    val close = { site.asking = null }
    val title = book?.title?.ifBlank { null } ?: "this guide"
    NuDialog(
        "Publish the guide",
        close,
        width = 520.dp,
        footer = {
            Action("Cancel", close)
            Action(
                if (state.deck == deckId) "Update the guide" else "Publish the guide",
                { site.publish(deckId); close() },
                primary = true,
                enabled = site.ready && book != null && site.working == null && site.foreign != null,
                reason = site.problem ?: site.working ?: if (book == null) "This deck has no guide yet" else if (site.foreign == null) "Reading the repository" else null,
            )
        },
    ) {
        // One form (§6.13): what happens first, in Medium when it cannot; then what goes, what stays and who reads it.
        Form {
            site.problem?.let { Words(it, medium = true) }
            if (site.problem == null) {
                Words(
                    "“$title” goes up at ${SitePublish.shownAt(state)}" + when {
                        state.deck == deckId -> ", over the copy there now."
                        state.deck.isNotBlank() -> ", in place of “${state.title}”."
                        else -> "."
                    },
                )
            }
            site.foreign?.let { SitePublish.replacing(it) }?.takeIf { it.isNotEmpty() }?.let { Words(it, medium = true) }
            site.foreignProblem?.let { Words(it, quiet = true) }
            review?.let { Words(it, medium = true) }
            if (!book?.methodology.isNullOrBlank()) Words("Includes the public Methodology text.", quiet = true)
            Column {
                Words("The published page includes the finished chapters, artwork, fonts and pictures.", quiet = true)
                Words("Notes, highlights, private review records and Heavy Swarm's chapters stay out of the public guide.", quiet = true)
                Words("Anyone with the address can read it. Where the guide quotes a course someone sells, check they are happy for it to be public.", quiet = true)
            }
        }
    }
}
