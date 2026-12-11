package com.kaiharimoto.mastertool.core.settings

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class SettingsCatalogTest {
    private val all = SettingsTopic.entries.toSet()

    @Test
    fun everyTopicIsReachableByNameAndBelongsToAPopulatedFamily() {
        assertEquals(SettingsFamily.entries.toSet(), all.map { it.family }.toSet())
        for (topic in all) {
            val result = SettingsCatalog.search(topic.title, all).first()
            assertEquals(SettingsMatch(topic, topic.title, null), result)
        }
    }

    @Test
    fun aliasesAndActionNamesFindTheOwningControls() {
        val expected = listOf(
            "RESTORE" to SettingsMatch(SettingsTopic.BACKUPS, "Restore", "Backups"),
            "font" to SettingsMatch(SettingsTopic.DISPLAY, "Text size", "Text size"),
            "crews" to SettingsMatch(SettingsTopic.MEMORY, "Studies as swarms", "Studies as swarms"),
            "delete permissions" to SettingsMatch(SettingsTopic.PERMISSIONS, "Deleting", "Deleting"),
            "offline art" to SettingsMatch(SettingsTopic.OFFLINE, "High-resolution art", "High-resolution art"),
            "speech model" to SettingsMatch(SettingsTopic.TEACHING, "Seminar speech model", "Seminar speech model"),
            "fact-check" to SettingsMatch(SettingsTopic.CONNECTIONS, "Chat settings", "Chat settings"),
            "licenses" to SettingsMatch(SettingsTopic.LICENCES, "Licences", null),
        )
        for ((query, match) in expected) {
            assertEquals(match, SettingsCatalog.search(query, all).first(), query)
        }
    }

    @Test
    fun exactLabelsOutrankRelatedWordsAndAmbiguousNamesKeepTheirTopic() {
        assertEquals("Reasoning", SettingsCatalog.search("reasoning", all).first().row)
        assertEquals("High-resolution art", SettingsCatalog.search(" HIGH   resolution-ART ", all).first().row)
        assertEquals(setOf(SettingsTopic.OPERATOR, SettingsTopic.SITE),
            SettingsCatalog.search("Token", all).filter { it.label == "Token" }.map { it.topic }.toSet())
        assertEquals(SettingsTopic.SITE, SettingsCatalog.search("site token", all).first().topic)
    }

    @Test
    fun unavailableTopicsProduceNoRowsOrHeadings() {
        val appearance = all.filterTo(mutableSetOf()) { it.family == SettingsFamily.APPEARANCE }
        assertTrue(SettingsCatalog.search("delete permissions", appearance).isEmpty())
        assertTrue(SettingsCatalog.search("font", emptySet()).isEmpty())
        assertTrue(SettingsCatalog.search("  ?!  ", all).isEmpty())
        assertTrue(SettingsCatalog.search("unobtainium", all).isEmpty())
        assertEquals(appearance, SettingsCatalog.search("appearance", appearance).map { it.topic }.toSet())
    }

    @Test
    fun dynamicAnchorsResolveToTheCurrentAssistantAndConnectionNames() {
        assertTrue(SettingsCatalog.matchesRow("Limit on connection", "Limit on My local model"))
        assertTrue(SettingsCatalog.matchesRow("Advisor on connection", "Advisor on Kai's API"))
        assertTrue(SettingsCatalog.matchesRow("Numbers from Ai's code", "Numbers from Chessy's code"))
        assertFalse(SettingsCatalog.matchesRow("Limit on connection", "Limit marks"))
        assertFalse(SettingsCatalog.matchesRow("Numbers from Ai's code", "Numbers from friends"))
        assertFalse(SettingsCatalog.matchesRow("Connection", "Connections"))
    }
}
