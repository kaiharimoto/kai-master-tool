package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.prep.IsoDate
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlin.test.Test
import kotlin.test.assertEquals

/** B142: the app's day is the person's own, on both sides of Greenwich, and not UTC's. */
class OwnDayTest {
    private val hour = 3_600_000L

    /** 2026-12-25 at [hours] past midnight, UTC. */
    private fun at(hours: Int) = IsoDate.epochDay("2026-12-25")!! * 24 * hour + hours * hour

    private fun app(utc: Int, ahead: Int) =
        TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default), clock = { at(utc) }, offset = ahead * hour)

    @Test
    fun theDayTurnsAtThePersonsMidnight() {
        // Nine in the evening of Christmas Eve in New York, and eight on Christmas morning in Tokyo the day before it is in London.
        for ((utc, ahead, day) in listOf(Triple(2, -5, "2026-12-24"), Triple(5, -5, "2026-12-25"), Triple(-1, 9, "2026-12-25"), Triple(16, 9, "2026-12-26"), Triple(12, 0, "2026-12-25"))) {
            val h = app(utc, ahead)
            assertEquals(day, h.prep.today(), "$utc:00 UTC, $ahead ahead")
            assertEquals(day, h.builder.today)
            assertEquals(day, h.builder.day(at(utc)), "and a version saved now says the same day")
        }
    }

    /** The countdown to an event typed as a day of the calendar: tomorrow is one day away all evening. */
    @Test
    fun theCountdownIsNotADayShortInTheEvening() {
        val h = app(utc = 2, ahead = -5)
        assertEquals(1, IsoDate.daysBetween(h.prep.today(), "2026-12-25"))
    }
}
