package com.kaiharimoto.neue.companion

import android.content.Context
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.findViewTreeLifecycleOwner
import com.kaiharimoto.mastertool.core.motion.Tilt
import com.kaiharimoto.neue.kit.rememberDeviceTilt
import kotlin.math.abs

/** Prefer fused gyro rotation. The existing gravity/accelerometer reader handles other phones. */
@Composable
internal actual fun rememberCompanionTilt(): State<Tilt?> {
    val context = LocalContext.current
    val view = LocalView.current
    val lifecycle = view.findViewTreeLifecycleOwner()?.lifecycle
    val manager = remember(context) { context.getSystemService(Context.SENSOR_SERVICE) as? SensorManager }
    val sensor = remember(manager) { manager?.getDefaultSensor(Sensor.TYPE_GAME_ROTATION_VECTOR) }
    var fallback by remember(sensor) { mutableStateOf(false) }
    if (manager == null || sensor == null || lifecycle == null || fallback) {
        return rememberDeviceTilt(on = lifecycle != null)
    }
    val shown = remember { mutableStateOf<Tilt?>(null) }
    DisposableEffect(manager, sensor, view, lifecycle) {
        val matrix = FloatArray(9)
        val tilt = CompanionTilt()
        var last = 0L
        var active = false
        val listener = object : SensorEventListener {
            override fun onSensorChanged(event: SensorEvent) {
                if (!active) return
                val dt = if (last == 0L) 0f else (event.timestamp - last) / 1_000_000_000f
                last = event.timestamp
                SensorManager.getRotationMatrixFromVector(matrix, event.values)
                val next = tilt.sample(matrix, view.display?.rotation ?: 0, dt)
                val previous = shown.value
                // Same steady-hand threshold as the table's tilt. A resting phone asks for no frames.
                if (previous == null || abs(previous.x - next.x) > 0.012f || abs(previous.y - next.y) > 0.012f) {
                    shown.value = next
                }
            }

            override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) = Unit
        }
        fun stop() {
            if (!active) return
            active = false
            manager.unregisterListener(listener)
            shown.value = null
        }
        val observer = LifecycleEventObserver { _, event ->
            when (event) {
                Lifecycle.Event.ON_RESUME -> if (!active) {
                    last = 0L
                    active = manager.registerListener(listener, sensor, SensorManager.SENSOR_DELAY_GAME)
                    if (!active) fallback = true
                }
                Lifecycle.Event.ON_PAUSE, Lifecycle.Event.ON_DESTROY -> stop()
                else -> Unit
            }
        }
        lifecycle.addObserver(observer)
        onDispose {
            lifecycle.removeObserver(observer)
            stop()
        }
    }
    return shown
}
