package com.kaiharimoto.neue.stores

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.descriptors.PolymorphicKind
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.descriptors.SerialKind
import kotlinx.serialization.descriptors.StructureKind
import kotlinx.serialization.descriptors.elementDescriptors
import kotlinx.serialization.descriptors.elementNames
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonClassDiscriminator
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * A made-up document of any stored shape, every field of it filled: a new field is in it at once, and one a reader forgets is
 * seen to be lost. Cards are 900000001 and on, which are nobody's.
 */
@OptIn(ExperimentalSerializationApi::class)
internal class Samples(private val named: Map<String, JsonElement> = emptyMap(), private val kind: String = "type") {
    fun of(d: SerialDescriptor): JsonElement = made(d, "", emptyList()) ?: JsonNull

    private fun made(d: SerialDescriptor, name: String, over: List<String>): JsonElement? {
        named["${over.lastOrNull()}.$name"]?.let { return it }
        named[name]?.let { return it }
        if (d.isInline) return made(d.getElementDescriptor(0), name, over)
        val type = d.serialName.removeSuffix("?")
        if (type.startsWith("kotlinx.serialization.json.")) return if (type.endsWith("Object")) JsonObject(mapOf("made" to JsonPrimitive("up"))) else JsonPrimitive("up")
        // A shape inside itself is there twice and no more.
        if (over.count { it == type.substringAfterLast('.') } > 1 || over.size > 14) return null
        return when (d.kind) {
            PrimitiveKind.STRING -> JsonPrimitive(words(name))
            PrimitiveKind.CHAR -> JsonPrimitive("m")
            PrimitiveKind.BOOLEAN -> JsonPrimitive(true)
            PrimitiveKind.DOUBLE, PrimitiveKind.FLOAT -> JsonPrimitive(0.25)
            PrimitiveKind.LONG -> JsonPrimitive(if (name.contains("seed", true)) 7L else AT)
            is PrimitiveKind -> JsonPrimitive(whole(name))
            SerialKind.ENUM -> JsonPrimitive(d.getElementName(minOf(1, d.elementsCount - 1)))
            StructureKind.LIST -> JsonArray(some(d.getElementDescriptor(0), name, over))
            StructureKind.MAP -> {
                val value = made(d.getElementDescriptor(1), name, over)
                val key = when (d.getElementDescriptor(0).kind) {
                    PrimitiveKind.STRING -> "made-up"
                    SerialKind.ENUM -> d.getElementDescriptor(0).getElementName(0)
                    else -> "900000001"
                }
                JsonObject(if (value == null) emptyMap() else mapOf(key to value))
            }
            StructureKind.CLASS, StructureKind.OBJECT -> filled(d, over)
            is PolymorphicKind -> some(d, name, over).firstOrNull()
            else -> null
        }
    }

    /** What a list of [d] holds: one, or one of each where there are several kinds. */
    private fun some(d: SerialDescriptor, name: String, over: List<String>): List<JsonElement> {
        if (d.kind != PolymorphicKind.SEALED || d.serialName.startsWith("kotlinx.")) return listOfNotNull(made(d, name.removeSuffix("s"), over))
        val word = (d.annotations.firstOrNull { it is JsonClassDiscriminator } as? JsonClassDiscriminator)?.discriminator ?: kind
        val self = d.serialName.substringAfterLast('.')
        if (over.count { it == self } > 1) return emptyList()
        return d.getElementDescriptor(1).elementDescriptors.toList().map { one ->
            JsonObject(mapOf(word to JsonPrimitive(one.serialName)) + filled(one, over + self))
        }
    }

    private fun filled(d: SerialDescriptor, over: List<String>): JsonObject {
        val own = d.serialName.removeSuffix("?").substringAfterLast('.')
        return JsonObject(
            d.elementNames.toList().mapIndexedNotNull { i, name -> made(d.getElementDescriptor(i), name, over + own)?.let { name to it } }.toMap(),
        )
    }

    private fun words(name: String): String = when {
        name.equals("deck", true) || name.endsWith("deckId", true) -> DECK
        name == "day" || name.endsWith("date", true) -> "2026-12-01"
        name.contains("url", true) -> "https://example.com/made-up"
        else -> "Made up $name"
    }

    private fun whole(name: String): Int = if (name.contains("card", true) || name == "code") CARD else 1

    companion object {
        const val AT = 1_797_800_000_000L
        const val CARD = 900_000_001
        const val DECK = "example-lanterns"
    }
}
