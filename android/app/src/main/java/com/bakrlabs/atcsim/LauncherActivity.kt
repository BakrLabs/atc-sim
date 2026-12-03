package com.bakrlabs.atcsim

import android.annotation.TargetApi
import android.app.Activity
import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.os.Build
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

class LauncherActivity : Activity() {
    private val green = Color.rgb(64, 255, 115)
    private lateinit var status: TextView
    private lateinit var log: TextView
    private lateinit var scroll: ScrollView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val pad = (12 * resources.displayMetrics.density).toInt()

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.BLACK)
            setPadding(pad, pad, pad, pad)
            fitsSystemWindows = true
        }

        status = label("", 12f)
        log = label("", 10f).apply { setTextIsSelectable(true) }
        scroll = ScrollView(this).apply { addView(log) }

        root.addView(label("ATC SIM", 22f, bold = true))
        root.addView(status)
        root.addView(scroll, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))

        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        val cell = {
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                setMargins(4, 8, 4, 0)
            }
        }
        row.addView(button("START") { startGame() }, cell())
        row.addView(button("COPY LOG") { copyLog() }, cell())
        row.addView(button("REFRESH") { refresh() }, cell())
        root.addView(row)

        setContentView(root)
    }

    override fun onResume() {
        super.onResume()
        refresh()
    }

    private fun label(text: String, size: Float, bold: Boolean = false) = TextView(this).apply {
        this.text = text
        textSize = size
        setTextColor(green)
        typeface = Typeface.create(Typeface.MONOSPACE, if (bold) Typeface.BOLD else Typeface.NORMAL)
    }

    private fun button(text: String, onClick: () -> Unit) = Button(this).apply {
        this.text = text
        setTextColor(green)
        typeface = Typeface.MONOSPACE
        setBackgroundColor(Color.rgb(20, 45, 28))
        setOnClickListener { onClick() }
    }

    private fun startGame() {
        startActivity(Intent().setClassName(packageName, "$packageName.MainActivity"))
    }

    private fun copyLog() {
        val clipboard = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        val text = status.text.toString() + "\n" + log.text
        clipboard.setPrimaryClip(ClipData.newPlainText("atc-sim log", text))
        Toast.makeText(this, "log copied", Toast.LENGTH_SHORT).show()
    }

    private fun refresh() {
        status.text = lastExits()
        log.text = "reading log..."
        Thread {
            val text = readLog()
            runOnUiThread {
                log.text = text
                scroll.post { scroll.fullScroll(View.FOCUS_DOWN) }
            }
        }.start()
    }

    private fun readLog(): String = try {
        val process = ProcessBuilder("logcat", "-d", "-v", "time", "-t", "600")
            .redirectErrorStream(true)
            .start()
        val text = process.inputStream.bufferedReader().use { it.readText() }
        text.ifBlank { "log is empty" }
    } catch (e: Exception) {
        "could not read log: ${e.message}"
    }

    @TargetApi(30)
    private fun lastExits(): String {
        if (Build.VERSION.SDK_INT < 30) return "previous exits: needs Android 11"
        val manager = getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
        val exits = manager.getHistoricalProcessExitReasons(packageName, 0, 3)
        if (exits.isEmpty()) return "no previous run recorded"
        val clock = SimpleDateFormat("HH:mm:ss", Locale.US)
        return exits.joinToString("\n") {
            "${clock.format(Date(it.timestamp))}  ${exitName(it.reason)}  ${it.description ?: ""}"
        }
    }

    private fun exitName(reason: Int) = when (reason) {
        ApplicationExitInfo.REASON_CRASH -> "CRASH"
        ApplicationExitInfo.REASON_CRASH_NATIVE -> "NATIVE CRASH"
        ApplicationExitInfo.REASON_ANR -> "ANR"
        ApplicationExitInfo.REASON_EXIT_SELF -> "EXIT"
        ApplicationExitInfo.REASON_SIGNALED -> "SIGNALED"
        ApplicationExitInfo.REASON_LOW_MEMORY -> "LOW MEMORY"
        ApplicationExitInfo.REASON_USER_REQUESTED -> "USER"
        else -> "EXIT $reason"
    }
}
