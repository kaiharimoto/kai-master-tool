package com.kaiharimoto.neue.site

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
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
import com.kaiharimoto.neue.kit.Body
import com.kaiharimoto.neue.kit.BtnSize
import com.kaiharimoto.neue.kit.BtnVariant
import com.kaiharimoto.neue.kit.MuButton
import com.kaiharimoto.neue.kit.MuDialog
import com.kaiharimoto.neue.kit.MuInput
import com.kaiharimoto.neue.kit.Small
import com.kaiharimoto.neue.platform.Platform
import com.kaiharimoto.neue.theme.Mu

/**
 * Settings › Your site (2026-12, `NEUE.md` §4φ): where the guide goes up (a GitHub repository and its branch), the token
 * that may write there, and the guide that is up, with Update and Take down. Putting a guide up is the reader's Publish.
 */
@Composable
fun SiteSection(site: SitePublisher, row: @Composable (label: String, help: String, onToggle: (() -> Unit)?, control: @Composable () -> Unit) -> Unit) {
    val c = Mu.colors
    val state = site.state
    LaunchedEffect(state) { site.refresh() }

    row(
        "Your site",
        "One guide at a time on your own site, such as labrynth.info: the reader's Publish puts the guide you choose there, in " +
            "place of the one before. Nothing goes up, changes or comes down but by your click, and never your notes or Heavy " +
            "Swarm's chapters.",
        null,
    ) {
        Small(
            when {
                state.deck.isNotBlank() -> "“${state.title}” is up at ${SitePublish.shownAt(state)}."
                state.repo.isNotBlank() -> "Nothing of yours is up at ${SitePublish.shownAt(state)}."
                else -> "Not set up."
            },
            color = c.ink70,
        )
    }

    var repo by remember(state.repo) { mutableStateOf(state.repo) }
    var branch by remember(state.branch) { mutableStateOf(state.branch) }
    val keep = { site.setRepo(repo, branch) }
    row(
        "Repository",
        "The GitHub repository your host builds the site from, as owner/name, and its branch. The app writes index.html " +
            "there and the site's icons beside it (${SitePublish.listed(SitePublish.ICONS)}); the rest of the repository is yours.",
        null,
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MuInput(repo, { repo = it.take(160) }, Modifier.widthIn(min = 180.dp, max = 280.dp), placeholder = "owner/name", mono = true, dense = true,
                    onSubmit = keep, onFocusChange = { if (!it) keep() })
                MuInput(branch, { branch = it.take(120) }, Modifier.widthIn(min = 72.dp, max = 120.dp), placeholder = "main", mono = true, dense = true,
                    onSubmit = keep, onFocusChange = { if (!it) keep() })
            }
            val typedProblem = if (repo.isBlank()) null else SitePublish.repoProblem(SitePublish.repoOf(repo)) ?: SitePublish.branchProblem(branch.trim())
            typedProblem?.let { Small(it, color = c.ink) }
        }
    }

    var token by remember { mutableStateOf("") }
    row(
        "Token",
        "A fine-grained GitHub token for that one repository, with Contents: read and write and nothing else. It is kept " +
            "with the app's secrets on this device: never synced, never in a backup.",
        null,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val save = { site.setToken(token); token = "" }
            MuInput(token, { token = it.trim().take(400) }, Modifier.widthIn(min = 160.dp, max = 240.dp),
                placeholder = if (site.hasToken) "Saved · type to change" else "None yet", secret = true, dense = true, onSubmit = save)
            MuButton("Save", save, variant = BtnVariant.SUBTLE, size = BtnSize.SM, enabled = token.isNotEmpty())
            if (site.hasToken && token.isEmpty()) MuButton("Remove", { site.setToken("") }, variant = BtnVariant.GHOST, size = BtnSize.SM)
            if (!site.hasToken) MuButton("Make one", { Platform.browse(SitePublish.TOKEN_PAGE) }, variant = BtnVariant.GHOST, size = BtnSize.SM, arrow = true)
        }
    }

    val busy = site.working
    row(
        "The guide that is up",
        when {
            busy != null -> busy
            site.problem != null && state.repo.isNotBlank() -> site.problem!!
            state.deck.isBlank() -> "Open a deck's guide in the reader and press Publish to put it up."
            site.behind -> "The guide has changed since it went up. Update puts it up as it is now."
            else -> site.said ?: "Up as it is in the reader."
        },
        null,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (state.deck.isNotBlank()) {
                MuButton("Update", { site.publish(state.deck) }, variant = if (site.behind) BtnVariant.SECONDARY else BtnVariant.SUBTLE, size = BtnSize.SM,
                    enabled = site.ready && busy == null, reason = site.problem ?: busy)
                MuButton("Take down", site::takeDown, variant = BtnVariant.SUBTLE, size = BtnSize.SM, enabled = site.ready && busy == null, reason = site.problem ?: busy)
            }
            if (state.address.isNotBlank()) MuButton("Open", { Platform.browse(state.address) }, variant = BtnVariant.GHOST, size = BtnSize.SM, arrow = true)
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
    val c = Mu.colors
    val state = site.state
    val book by produceState<GuideBook?>(null, deckId) { value = site.book(deckId) }
    // What stands in the repository that the app did not write: said before it is replaced, and replaced only at the blob said.
    val survey by produceState<SitePublisher.Survey?>(null, deckId, state.repo, state.branch) { value = site.survey() }
    val close = { site.asking = null }
    val title = book?.title?.ifBlank { null } ?: "this guide"
    MuDialog(
        "Publish the guide",
        close,
        width = 520.dp,
        footer = {
            MuButton("Cancel", close, variant = BtnVariant.GHOST)
            MuButton(
                if (state.deck == deckId) "Update it" else "Publish",
                { site.publish(deckId, survey?.foreign.orEmpty()); close() },
                variant = BtnVariant.PRIMARY,
                enabled = site.ready && book != null && site.working == null,
                reason = site.problem ?: site.working ?: if (book == null) "This deck has no guide yet" else null,
            )
        },
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            site.problem?.let { Body(it) }
            if (site.problem == null) {
                Body(
                    "“$title” goes up at ${SitePublish.shownAt(state)}" + when {
                        state.deck == deckId -> ", over the copy there now."
                        state.deck.isNotBlank() -> ", in place of “${state.title}”."
                        else -> "."
                    },
                )
            }
            if (site.problem == null) {
                val s = survey
                when {
                    s == null -> Small("Looking at what is in the repository…", color = c.ink70)
                    s.problem != null -> Small("The repository could not be read, so nothing the app did not write will be replaced: ${s.problem}", color = c.ink70)
                    else -> SitePublish.replacing(s.foreign.keys)?.let { Body(it) }
                }
            }
            Small(
                "What goes: every chapter as the reader shows it, and every card in the artwork you chose. One page, fonts and " +
                    "pictures inside it, and the site's icons beside it (Ai's mark, left there if you take the guide down).",
                color = c.ink70,
            )
            Small("What stays here: your notes and highlights, and Heavy Swarm's chapters.", color = c.ink70)
            Small("Anyone with the address can read it. Where the guide quotes a course someone sells, check they are happy for it to be public.", color = c.ink70)
        }
    }
}
