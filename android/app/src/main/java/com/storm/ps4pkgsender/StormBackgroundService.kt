package com.storm.ps4pkgsender

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager

class StormBackgroundService : Service() {

    companion object {
        private const val CH_ID = "storm_ps4_bg"
        private const val NOTIF_ID = 42001
        private const val ACT_STOP = "com.storm.ps4pkgsender.STOP"
    }

    private val handler = Handler(Looper.getMainLooper())
    private var wakeLock: PowerManager.WakeLock? = null
    private var wifiLock: WifiManager.WifiLock? = null
    private var multicastLock: WifiManager.MulticastLock? = null
    private var lastNotifText: String = ""
    private var idleGraceTicks: Int = 3

    private val poller = object : Runnable {
        override fun run() {
            val count = runCatching { RustCore.getActiveTaskCount() }.getOrDefault(0)
            if (count <= 0) {
                if (idleGraceTicks > 0) {
                    idleGraceTicks -= 1
                    handler.postDelayed(this, 1500)
                    return
                }
                // Release dataSync FGS quota cleanly when idle (Android 15/16 6h limit)
                stopForeground(STOP_FOREGROUND_REMOVE)
                stopSelf()
                return
            }
            idleGraceTicks = 2
            val label = runCatching { RustCore.getActiveTaskLabel() }.getOrDefault("")
            val text = if (label.isNotBlank()) label else "STORM PS4 PKG SENDER ($count)"
            if (text != lastNotifText) {
                lastNotifText = text
                val canNotify = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
                    checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) == android.content.pm.PackageManager.PERMISSION_GRANTED
                if (canNotify) {
                    val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
                    nm.notify(NOTIF_ID, buildNotification(text))
                }
            }
            handler.postDelayed(this, 1500)
        }
    }

    override fun onCreate() {
        super.onCreate()
        createChannel()
        val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
        wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "STORM:Ps4SenderBg").apply {
            setReferenceCounted(false)
            acquire(2 * 60 * 60 * 1000L)
        }
        val wm = applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
        val wifiMode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            WifiManager.WIFI_MODE_FULL_LOW_LATENCY
        } else {
            @Suppress("DEPRECATION")
            WifiManager.WIFI_MODE_FULL_HIGH_PERF
        }
        wifiLock = wm.createWifiLock(wifiMode, "STORM:Ps4SenderWifi").apply {
            setReferenceCounted(false)
            acquire()
        }
        multicastLock = wm.createMulticastLock("STORM:Ps4SenderMcast").apply {
            setReferenceCounted(false)
            acquire()
        }
        lastNotifText = "STORM PS4 PKG SENDER"
        startForeground(NOTIF_ID, buildNotification(lastNotifText))
        handler.postDelayed(poller, 1500)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACT_STOP) {
            runCatching { RustCore.cancelAllTasks() }
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
            return START_NOT_STICKY
        }
        return START_NOT_STICKY
    }

    // Android 15/16 (targetSdk 36) dataSync FGS timeout compliance: stop cleanly instead of crashing
    override fun onTimeout(startId: Int, fgsType: Int) {
        handler.removeCallbacks(poller)
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf(startId)
    }

    private fun createChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val ch = NotificationChannel(CH_ID, "Background Tasks", NotificationManager.IMPORTANCE_LOW)
            val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            nm.createNotificationChannel(ch)
        }
    }

    private fun buildNotification(text: String): Notification {
        val openPi = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        val stopPi = PendingIntent.getService(
            this, 1, Intent(this, StormBackgroundService::class.java).setAction(ACT_STOP),
            PendingIntent.FLAG_IMMUTABLE
        )
        val b = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(this, CH_ID)
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(this)
        }
        return b.setContentTitle("STORM PS4 PKG SENDER")
            .setContentText(text)
            .setSmallIcon(R.drawable.ic_stat_storm)
            .setContentIntent(openPi)
            .setOngoing(true)
            .addAction(0, "Stop", stopPi)
            .build()
    }

    override fun onDestroy() {
        handler.removeCallbacks(poller)
        runCatching { multicastLock?.release() }
        runCatching { wakeLock?.release() }
        runCatching { wifiLock?.release() }
        super.onDestroy()
    }

    override fun onBind(intent: Intent?): IBinder? = null
}
