package com.kaiharimoto.mastertool.core.parity

import com.kaiharimoto.mastertool.core.ai.report.book.BookStyle
import com.kaiharimoto.mastertool.core.ai.rules.GameRulesSkill
import com.kaiharimoto.mastertool.core.ai.rules.RulesPrimer
import com.kaiharimoto.mastertool.core.ai.skills.BuiltInSkills
import com.kaiharimoto.mastertool.core.ai.skills.CourseSkills
import com.kaiharimoto.mastertool.core.ai.skills.DeckSkills
import com.kaiharimoto.mastertool.core.ai.skills.EffectsSkills
import com.kaiharimoto.mastertool.core.ai.skills.MapperSkills
import com.kaiharimoto.mastertool.core.ai.skills.ShootoutSkills
import com.kaiharimoto.mastertool.core.ai.skills.Skill
import com.kaiharimoto.mastertool.core.ai.skills.Skills

/*
 * R6.4a, `ai-skills`: Ai's skills: how a file is read, written, named, listed and replaced, and every one the app ships
 * with the phase it came in, and the rules always in its prompt. Kotlin's texts name real cards, so each is held by its
 * SHA-256 and length and never written here.
 */
internal object ParityAiSkills {
    fun lane(): ParityLane {
        val a = Asking()
        texts(a)
        catalogue(a)
        files(a)
        return ParityLane("ai-skills", "com.kaiharimoto.mastertool.core.ai.skills and ai.rules: Skill, Skills, BuiltInSkills and every shipped skill's text, GameRulesSkill, RulesPrimer (texts by their SHA-256 and length)", a.cases)
    }

    private fun texts(a: Asking) {
        val all = listOf(
            "PLAYBOOK_STEP" to DeckSkills.PLAYBOOK_STEP, "MATCHUP_STEP" to DeckSkills.MATCHUP_STEP, "FINE_TUNING" to DeckSkills.FINE_TUNING, "SELF_STUDY" to DeckSkills.SELF_STUDY, "FIRST_PRINCIPLES" to DeckSkills.FIRST_PRINCIPLES, "SEMINAR" to DeckSkills.SEMINAR,
            "ABOUT_YOU" to DeckSkills.ABOUT_YOU, "TOURNAMENT_PREP" to DeckSkills.TOURNAMENT_PREP, "DECK_FROM_PICTURE" to DeckSkills.DECK_FROM_PICTURE, "DECK_FROM_VIDEO" to DeckSkills.DECK_FROM_VIDEO, "REFACTOR_GUIDE" to DeckSkills.REFACTOR_GUIDE, "WRITE_GUIDE" to DeckSkills.WRITE_GUIDE,
            "DECK_PROFILE" to DeckSkills.DECK_PROFILE, "SLIDE_DESIGN" to DeckSkills.SLIDE_DESIGN, "RESTYLE" to DeckSkills.RESTYLE, "DUEL_TABLE" to DeckSkills.DUEL_TABLE, "AI_WORLD" to DeckSkills.AI_WORLD, "WORLD_APP" to DeckSkills.WORLD_APP,
            "STUDY" to CourseSkills.STUDY, "REPLAY" to CourseSkills.REPLAY, "CONSOLIDATE" to CourseSkills.CONSOLIDATE, "DISTIL" to CourseSkills.DISTIL, "AUTHOR" to EffectsSkills.AUTHOR, "GAMEPLAY_MAPPER" to MapperSkills.GAMEPLAY_MAPPER,
            "JUDGE" to ShootoutSkills.JUDGE, "PRIORS" to ShootoutSkills.PRIORS, "INTERVIEW" to ShootoutSkills.INTERVIEW, "GAME_RULES" to GameRulesSkill.BODY, "PRIMER" to RulesPrimer.TEXT, "OFFICIAL" to RulesPrimer.OFFICIAL, "EDITORIAL" to BookStyle.EDITORIAL,
        )
        for ((name, text) in all) a.ask("the text $name", "text", "name" to name) { digested(text) }
    }

    private fun catalogue(a: Asking) {
        for (phase in 0..4) a.ask("the skills of a build at phase $phase", "upTo", "phase" to phase) { BuiltInSkills.upTo(phase).map { listOf(it.name, digested(it.description), digested(it.body), it.builtIn) } }
        a.ask("every skill the app ships, in the prompt's list and as files", "all") { BuiltInSkills.all.let { all -> listOf(all.map { it.name }, digested(Skills.index(all)), all.map { digested(it.render()) }) } }
        a.ask("every skill the app ships, read back from its file", "readBack") { BuiltInSkills.all.map { Skills.parse(it.render(), builtIn = true) == it } }
    }

    private fun shown(s: Skill?) = s?.let { listOf(it.name, it.description, it.body, it.builtIn) }

    private fun files(a: Asking) {
        val files = listOf(
            "---\nname: Fox Lines\ndescription: Lines with the Fox.\n---\n\n# Fox\n1. Summon.\n", "---\r\nname: fox\r\ndescription: \"Quoted: twice\"\r\n---\r\nBody\r\n", "# A heading\nWords.", "\n\n  ## Second line said  \nWords", "---\nname:\n---\nBody", "---\ndescription: No name\n---\nBody",
            "---\nname: a\nNAME : b\nmodel: x\n---\n---\nBody", "---\nname: never closed\nBody", "---\n---\nBody", "---\nname: ---\n---\nBody", "--- \nname: a\n---\nBody", "", "---\nname: a\n---", "---\nname: a\n---more\nBody", "---\nname: \"  \"\n---\nBody", "---\nname: \u00c9mber\u00a0Fox!\ndescription:\n---\n\n\n# " + "w".repeat(130),
            "---\nname: a\ndescription: x\ndescription: y\n---\nBody",
        )
        for ((i, f) in (files + ParityStir.texts("skills", files, listOf("---", "---\n", "\n", "name: ", "description: ", "\"", "# ", ":", "\r\n", " ", "\n---\n"))).withIndex()) for (fallback in listOf(null, "Its Folder")) a.ask("a skill's file ${i + 1}" + if (fallback == null) "" else ", with its folder's name", "parse", "text" to f, "fallback" to fallback, "builtIn" to (i % 2 == 0)) { shown(Skills.parse(f, fallback, i % 2 == 0)) }
        val names = listOf("Fox Lines", "  fox--LINES__2 ", "\u00c9mber", "!!!", "", "a".repeat(80), "x " + "b".repeat(70), "-a-", "\u0130stanbul", "\u212aelvin")
        a.ask("names as files", "slug", "of" to names) { names.map { listOf(Skills.slug(it), Skills.path(it)) } }
        val paths = listOf("skills/fox/SKILL.md", "skills/SKILL.md", "skills//SKILL.md", "ai/skills/fox/SKILL.md", "skills/fox/skill.md", "skills/a/b/SKILL.md", "skills/foxSKILL.md", "skills/SKILL.md/fox")
        a.ask("which paths are skills", "isPath", "of" to paths) { paths.map { Skills.isPath(it) } }
        val app = listOf(Skill("b", "App's b", "B", true), Skill("a", "App's a", "A", true), Skill("c", "App's c", "C", true))
        val own = listOf(Skill("Z", "Yours", " Z \n"), Skill("b", "Yours b", "B2"), Skill("b", "Yours b again", "B3"))
        for ((n, x, y) in listOf(Triple("both", app, own), Triple("none of its own", app, emptyList()), Triple("only its own", emptyList(), own))) a.ask("the skills in force, $n", "merge", "app" to x.map(::shown), "own" to y.map(::shown)) {
            Skills.merge(x, y).let { all -> listOf(all.map(::shown), Skills.index(all), all.map { it.render() }) }
        }
        a.ask("the list is sorted", "index", "of" to app.map(::shown)) { Skills.index(app) }
    }
}
