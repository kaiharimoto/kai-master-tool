package com.kaiharimoto.neue.platform

import java.util.Locale

/**
 * Numbers and dates are written as the English sentences they stand in, whatever the system's language is (B579): one in Arabic
 * gave `١٢٬٣٤٥ cards`, one in German `12.345`, and one in Thai the year 2569. What the person types, and which of a letter's forms
 * their fonts choose, stay the system's.
 */
object EnglishFormats {
    /** Asked before anything is written. Android sets the system's again each time its settings change. */
    fun keep() = Locale.setDefault(Locale.Category.FORMAT, Locale.US)
}
