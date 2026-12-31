package com.storm.ps4pkgsender

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.app.AlertDialog
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.storage.StorageManager
import android.provider.OpenableColumns
import android.provider.Settings
import android.view.InputDevice
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import android.webkit.CookieManager
import android.webkit.JavascriptInterface
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.Toast
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.util.Locale

class MainActivity : Activity() {

    companion object {
        private const val REQ_PICK_FILES = 2001
        private const val REQ_PICK_FOLDER = 2002
        private const val REQ_NOTIFY = 1002
        private const val THEME_PREFS = "storm_prism_theme_prefs"
        private const val KEY_THEME_IS_LIGHT = "isLight"
        private const val KEY_THEME_BG_HEX = "bgHex"
        private const val DEFAULT_THEME_BG_HEX = "#0A091C"
    }

    private lateinit var webView: WebView
    private var serverPort: Int = 0
    private var sessionToken: String = ""
    private var pendingFolderTarget: String = "downloads"
    private var pendingPickMode: String = "pkg"
    private var remotePlayActive: Boolean = false
    private var currentLightTheme: Boolean = false
    private var currentBgColor: Int = Color.parseColor("#0A091C")
    private var customFullscreenView: View? = null
    private var customFullscreenCallback: WebChromeClient.CustomViewCallback? = null
    private var authDialog: AlertDialog? = null

    private val stormRoot: File
        get() = File(Environment.getExternalStorageDirectory(), "STORM PS4 PKG SENDER")

    private fun hasAllFilesAccess(): Boolean {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Environment.isExternalStorageManager()
        } else {
            checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED
        }
    }

    private fun activeDataDir(): File {
        // Security: always keep settings.json, credentials, and Remote Play keys inside app-private filesDir
        return File(filesDir, "storm_ps4_pkg_sender").apply { mkdirs() }
    }

    private fun migrateLegacySharedSettingsToPrivateIfNeeded() {
        if (!hasAllFilesAccess()) return
        runCatching {
            val privDir = activeDataDir()
            val privSettings = File(privDir, "settings.json")
            val pubSettings = File(stormRoot, "settings.json")
            if (pubSettings.exists()) {
                if (!privSettings.exists()) {
                    pubSettings.copyTo(privSettings, overwrite = false)
                }
                if (privSettings.exists()) {
                    pubSettings.delete()
                    File(stormRoot, "settings.good.bak").delete()
                }
            }
        }.onFailure {
            android.util.Log.w("MainActivity", "Failed to migrate legacy shared settings: ${it.message}")
        }
    }

    private fun detectOsLanguage(): String {
        val loc = Locale.getDefault().language.lowercase(Locale.ROOT)
        return when (loc) {
            "de", "en", "es", "fr", "it", "vi", "be", "ru", "uk", "ur", "ar", "hi", "bn", "ja", "zh" -> loc
            "pt" -> "pt-BR"
            else -> "en"
        }
    }

    private fun startBackgroundServiceIfActive() {
        val count = runCatching { RustCore.getActiveTaskCount() }
            .onFailure { android.util.Log.w("MainActivity", "Failed to query active task count: ${it.message}") }
            .getOrDefault(0)
        if (count <= 0) return
        runCatching {
            val fgsIntent = Intent(this, StormBackgroundService::class.java)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                startForegroundService(fgsIntent)
            } else {
                startService(fgsIntent)
            }
        }.onFailure {
            android.util.Log.w("MainActivity", "Failed to start StormBackgroundService: ${it.message}")
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        @Suppress("DEPRECATION")
        window.statusBarColor = Color.TRANSPARENT
        @Suppress("DEPRECATION")
        window.navigationBarColor = Color.TRANSPARENT

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQ_NOTIFY)
        }

        migrateLegacySharedSettingsToPrivateIfNeeded()
        val dataDir = activeDataDir()
        val endpoint = RustCore.startServer(dataDir.absolutePath, detectOsLanguage())
        registerExternalOtgRoots()
        val parts = endpoint.split(":", limit = 2)
        serverPort = parts.getOrNull(0)?.toIntOrNull() ?: 0
        sessionToken = parts.getOrNull(1) ?: ""

        val themePrefs = getSharedPreferences(THEME_PREFS, Context.MODE_PRIVATE)
        currentLightTheme = themePrefs.getBoolean(KEY_THEME_IS_LIGHT, false)
        val savedBgHex = themePrefs.getString(KEY_THEME_BG_HEX, DEFAULT_THEME_BG_HEX) ?: DEFAULT_THEME_BG_HEX
        runCatching {
            currentBgColor = Color.parseColor(savedBgHex)
        }.onFailure {
            android.util.Log.w("MainActivity", "Failed to parse saved theme bgHex '$savedBgHex': ${it.message}")
            currentBgColor = Color.parseColor(if (currentLightTheme) "#F8FAFD" else DEFAULT_THEME_BG_HEX)
        }
        runCatching {
            window.decorView.setBackgroundColor(currentBgColor)
        }.onFailure {
            android.util.Log.w("MainActivity", "Failed to apply initial window background color: ${it.message}")
        }

        webView = WebView(this)
        webView.setBackgroundColor(currentBgColor)
        val ws = webView.settings
        ws.javaScriptEnabled = true
        ws.domStorageEnabled = true
        ws.databaseEnabled = true
        ws.allowFileAccess = false
        ws.allowContentAccess = false
        ws.mediaPlaybackRequiresUserGesture = false
        ws.mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
        ws.useWideViewPort = true
        ws.loadWithOverviewMode = false
        ws.textZoom = 100

        CookieManager.getInstance().setAcceptCookie(true)
        val originPrefix = "http://127.0.0.1:$serverPort/"
        webView.webChromeClient = object : WebChromeClient() {
            override fun onShowCustomView(view: View?, callback: CustomViewCallback?) {
                if (view == null) return
                customFullscreenView?.let { (window.decorView as? ViewGroup)?.removeView(it) }
                customFullscreenView = view
                customFullscreenCallback = callback
                (window.decorView as? ViewGroup)?.addView(
                    view,
                    FrameLayout.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT
                    )
                )
                applyImmersiveFullscreen()
            }

            override fun onHideCustomView() {
                customFullscreenView?.let { (window.decorView as? ViewGroup)?.removeView(it) }
                customFullscreenView = null
                customFullscreenCallback?.onCustomViewHidden()
                customFullscreenCallback = null
                applyImmersiveFullscreen()
            }
        }
        webView.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
                val u = request?.url?.toString() ?: return false
                if (u.startsWith(originPrefix) || u == "about:blank") return false
                if (u.startsWith("https://") || u.startsWith("http://")) {
                    runCatching { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(u))) }
                        .onFailure { android.util.Log.w("MainActivity", "Failed to open external URL '$u': ${it.message}") }
                }
                return true
            }

            override fun onRenderProcessGone(view: WebView?, detail: android.webkit.RenderProcessGoneDetail?): Boolean {
                android.util.Log.w("MainActivity", "WebView renderer gone; reloading UI")
                runOnUiThread {
                    runCatching {
                        webView.reload()
                    }.onFailure {
                        recreate()
                    }
                }
                return true
            }
        }
        webView.addJavascriptInterface(AndroidBridge(), "StormAndroid")
        setContentView(webView)
        installWindowInsetsBridge()
        applyImmersiveFullscreen()
        enablePhoneGameBoosterIntegration()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(
                android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT
            ) {
                handleBackAction()
            }
        }
        window.decorView.post { if (!isFinishing && !isDestroyed) applyImmersiveFullscreen() }
        webView.loadUrl("http://127.0.0.1:$serverPort/?token=$sessionToken")
        handleIncomingIntent(intent)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && !hasAllFilesAccess()) {
            val prefs = getSharedPreferences("storm_prefs", Context.MODE_PRIVATE)
            if (!prefs.getBoolean("asked_all_files_once", false)) {
                prefs.edit().putBoolean("asked_all_files_once", true).apply()
                runCatching {
                    startActivity(Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:$packageName")))
                }.onFailure {
                    android.util.Log.w("MainActivity", "Failed to launch all-files access settings: ${it.message}")
                }
            }
        }
    }

    private fun installWindowInsetsBridge() {
        webView.setOnApplyWindowInsetsListener { v, insets ->
            val density = resources.displayMetrics.density.coerceAtLeast(1f)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                val sys = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
                val ime = insets.getInsets(WindowInsets.Type.ime())
                val top = (sys.top / density).toInt()
                val right = (sys.right / density).toInt()
                val bottom = (sys.bottom / density).toInt()
                val left = (sys.left / density).toInt()
                val imeBottom = (ime.bottom / density).toInt()
                webView.post {
                    webView.evaluateJavascript(
                        "window.__stormApplyInsets && window.__stormApplyInsets($top,$right,$bottom,$left,$imeBottom);",
                        null
                    )
                }
            }
            v.onApplyWindowInsets(insets)
        }
    }

    private fun handleBackAction() {
        if (customFullscreenView != null) {
            customFullscreenCallback?.onCustomViewHidden()
            return
        }
        if (!::webView.isInitialized) {
            finish()
            return
        }
        webView.evaluateJavascript(
            "(window.__stormOnBack ? window.__stormOnBack() : (window.__stormBack ? window.__stormBack() : false))"
        ) { res ->
            val handled = res?.trim()?.equals("true", ignoreCase = true) == true
            if (!handled) {
                runOnUiThread { finish() }
            }
        }
    }

    private fun handleIncomingIntent(intent: Intent?) {
        if (intent == null) return
        val uris = mutableListOf<Uri>()
        when (intent.action) {
            Intent.ACTION_VIEW -> intent.data?.let { uris.add(it) }
            Intent.ACTION_SEND -> {
                @Suppress("DEPRECATION")
                (intent.getParcelableExtra(Intent.EXTRA_STREAM) as? Uri)?.let { uris.add(it) }
            }
        }
        if (uris.isNotEmpty()) {
            importPickedUris(uris, "pkg")
        }
    }

    private fun importPickedUris(uris: List<Uri>, mode: String) {
        Thread({
            val out = JSONArray()
            for (u in uris) {
                resolveDirectFilePath(u)?.let { direct ->
                    out.put(direct)
                } ?: copyUriToCache(u)?.let { cached ->
                    out.put(cached)
                }
            }
            if (out.length() > 0) {
                RustCore.onFilesPicked(out.toString(), mode)
            }
        }, "storm-file-import").start()
    }

    private fun showBuiltinFileBrowser(startDir: File, mode: String) {
        val dir = if (startDir.exists() && startDir.isDirectory) startDir else Environment.getExternalStorageDirectory()
        val items = mutableListOf<File>()
        dir.parentFile?.let { if (it.canRead()) items.add(it) }
        val children = dir.listFiles()?.filter { it.canRead() }
            ?.sortedWith(compareByDescending<File> { it.isDirectory }.thenBy { it.name.lowercase(Locale.ROOT) })
            ?: emptyList()
        items.addAll(children)
        val labels = items.mapIndexed { idx, f ->
            if (idx == 0 && dir.parentFile != null && f == dir.parentFile) ".. (${f.name.ifBlank { "/" }})"
            else if (f.isDirectory) "[DIR] ${f.name}"
            else f.name
        }.toTypedArray()

        AlertDialog.Builder(this)
            .setTitle(dir.absolutePath)
            .setItems(labels) { _, which ->
                val chosen = items[which]
                if (chosen.isDirectory) {
                    showBuiltinFileBrowser(chosen, mode)
                } else {
                    val arr = JSONArray().put(chosen.absolutePath)
                    RustCore.onFilesPicked(arr.toString(), mode)
                }
            }
            .setNegativeButton(android.R.string.cancel, null)
            .show()
    }

    private fun showBuiltinFolderBrowser(startDir: File, target: String) {
        val dir = if (startDir.exists() && startDir.isDirectory) startDir else Environment.getExternalStorageDirectory()
        val dirs = mutableListOf<File>()
        dir.parentFile?.let { if (it.canRead()) dirs.add(it) }
        val children = dir.listFiles()?.filter { it.isDirectory && it.canRead() }
            ?.sortedBy { it.name.lowercase(Locale.ROOT) }
            ?: emptyList()
        dirs.addAll(children)
        val labels = dirs.mapIndexed { idx, f ->
            if (idx == 0 && dir.parentFile != null && f == dir.parentFile) ".." else "[DIR] ${f.name}"
        }.toTypedArray()

        AlertDialog.Builder(this)
            .setTitle(dir.absolutePath)
            .setItems(labels) { _, which ->
                showBuiltinFolderBrowser(dirs[which], target)
            }
            .setPositiveButton(android.R.string.ok) { _, _ ->
                RustCore.onFolderPicked(dir.absolutePath, target)
            }
            .setNegativeButton(android.R.string.cancel, null)
            .show()
    }

    inner class AndroidBridge {
        @JavascriptInterface
        fun onAction(jsonStr: String) {
            runOnUiThread {
                val obj = runCatching { JSONObject(jsonStr) }
                    .onFailure { android.util.Log.w("MainActivity", "Invalid AndroidBridge JSON payload: ${it.message}") }
                    .getOrNull() ?: return@runOnUiThread
                when (obj.optString("action")) {
                    "pickFiles" -> {
                        pendingPickMode = obj.optString("mode", "pkg").ifBlank { "pkg" }
                        if (hasAllFilesAccess()) {
                            showBuiltinFileBrowser(stormRoot, pendingPickMode)
                            return@runOnUiThread
                        }
                        val opened = runCatching {
                            val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                                addCategory(Intent.CATEGORY_OPENABLE)
                                type = "*/*"
                                putExtra(Intent.EXTRA_ALLOW_MULTIPLE, pendingPickMode == "pkg")
                            }
                            startActivityForResult(intent, REQ_PICK_FILES)
                        }.onFailure {
                            android.util.Log.w("MainActivity", "ACTION_OPEN_DOCUMENT failed: ${it.message}")
                        }.isSuccess
                        if (!opened) {
                            val fallbackOpened = runCatching {
                                val fb = Intent(Intent.ACTION_GET_CONTENT).apply {
                                    addCategory(Intent.CATEGORY_OPENABLE)
                                    type = "*/*"
                                    putExtra(Intent.EXTRA_ALLOW_MULTIPLE, pendingPickMode == "pkg")
                                }
                                startActivityForResult(fb, REQ_PICK_FILES)
                            }.onFailure {
                                android.util.Log.w("MainActivity", "ACTION_GET_CONTENT fallback failed: ${it.message}")
                            }.isSuccess
                            if (!fallbackOpened) {
                                showBuiltinFileBrowser(activeDataDir(), pendingPickMode)
                            }
                        }
                    }
                    "pickFolder" -> {
                        pendingFolderTarget = obj.optString("target", "downloads")
                        if (hasAllFilesAccess()) {
                            showBuiltinFolderBrowser(stormRoot, pendingFolderTarget)
                            return@runOnUiThread
                        }
                        val opened = runCatching {
                            startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), REQ_PICK_FOLDER)
                        }.onFailure {
                            android.util.Log.w("MainActivity", "ACTION_OPEN_DOCUMENT_TREE failed: ${it.message}")
                        }.isSuccess
                        if (!opened) {
                            showBuiltinFolderBrowser(activeDataDir(), pendingFolderTarget)
                        }
                    }
                    "setSystemUiTheme" -> {
                        currentLightTheme = obj.optBoolean("isLight", false)
                        val fallbackHex = if (currentLightTheme) "#F8FAFD" else DEFAULT_THEME_BG_HEX
                        val rawHex = obj.optString("bg", fallbackHex).trim().ifBlank { fallbackHex }
                        var resolvedHex = rawHex
                        runCatching {
                            currentBgColor = Color.parseColor(rawHex)
                        }.onFailure {
                            android.util.Log.w("MainActivity", "Failed to parse theme color '$rawHex': ${it.message}")
                            resolvedHex = fallbackHex
                            currentBgColor = Color.parseColor(fallbackHex)
                        }
                        getSharedPreferences(THEME_PREFS, Context.MODE_PRIVATE)
                            .edit()
                            .putBoolean(KEY_THEME_IS_LIGHT, currentLightTheme)
                            .putString(KEY_THEME_BG_HEX, resolvedHex)
                            .apply()
                        runCatching {
                            window.decorView.setBackgroundColor(currentBgColor)
                        }.onFailure {
                            android.util.Log.w("MainActivity", "Failed to update window background color: ${it.message}")
                        }
                        webView.setBackgroundColor(currentBgColor)
                        applyImmersiveFullscreen()
                    }
                    "ensureBackgroundService" -> {
                        startBackgroundServiceIfActive()
                    }
                    "openExternal" -> {
                        val u = obj.optString("url")
                        if (u.startsWith("https://") || u.startsWith("http://")) {
                            runCatching { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(u))) }
                                .onFailure { android.util.Log.w("MainActivity", "Failed to launch external browser for '$u': ${it.message}") }
                        }
                    }
                    "authBrowser" -> {
                        val site = obj.optString("site", "pshome")
                        val url = obj.optString("url", "https://pshome.org/for-ps4/")
                        showAuthBrowserDialog(site, url)
                    }
                    "copyText" -> {
                        val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                        cm.setPrimaryClip(ClipData.newPlainText("STORM", obj.optString("text")))
                    }
                    "sharePath", "openPath" -> {
                        val path = obj.optString("path")
                        val f = File(path)
                        if (f.exists()) {
                            Toast.makeText(this@MainActivity, f.absolutePath, Toast.LENGTH_SHORT).show()
                        }
                    }
                    "exitApp" -> {
                        runCatching { RustCore.cancelAllTasks() }
                            .onFailure { android.util.Log.w("MainActivity", "Failed to cancel tasks on exit: ${it.message}") }
                        runCatching { stopService(Intent(this@MainActivity, StormBackgroundService::class.java)) }
                            .onFailure { android.util.Log.w("MainActivity", "Failed to stop background service on exit: ${it.message}") }
                        finishAndRemoveTask()
                    }
                    "setRemotePlayMode" -> {
                        val active = obj.optBoolean("active", false)
                        val landscape = obj.optBoolean("landscape", active)
                        remotePlayActive = active
                        if (active) {
                            window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                            if (landscape) {
                                requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
                            }
                        } else {
                            window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                            requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
                        }
                        applyImmersiveFullscreen()
                    }
                    "installApk" -> {
                        val path = obj.optString("path")
                        val f = File(path)
                        if (f.exists()) {
                            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !packageManager.canRequestPackageInstalls()) {
                                runCatching {
                                    startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:$packageName")))
                                }.onFailure {
                                    android.util.Log.w("MainActivity", "Failed to open unknown app sources settings: ${it.message}")
                                }
                                return@runOnUiThread
                            }
                            val uri = StormFileProvider.getUriForFile(this@MainActivity, f)
                            val inst = Intent(Intent.ACTION_VIEW).apply {
                                setDataAndType(uri, "application/vnd.android.package-archive")
                                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
                            }
                            runCatching { startActivity(inst) }
                                .onFailure { android.util.Log.w("MainActivity", "Failed to start APK installer intent: ${it.message}") }
                        }
                    }
                }
            }
        }
    }

    private fun isAllowedAuthHost(site: String, rawUrl: String?): Boolean {
        val uri = runCatching { Uri.parse(rawUrl ?: "") }
            .onFailure { android.util.Log.w("MainActivity", "Failed to parse auth URL '$rawUrl': ${it.message}") }
            .getOrNull() ?: return false
        if (!uri.scheme.equals("https", ignoreCase = true)) return false
        val host = uri.host?.lowercase() ?: return false
        val allowed = when (site.lowercase()) {
            "pshome" -> listOf("pshome.org")
            "rutracker" -> listOf("rutracker.org", "rutracker.net", "rutracker.nl")
            "dlpsgame" -> listOf("dlpsgame.com", "dlpsgame.org")
            "catorrent" -> listOf("catorrent.net")
            "ps4torrent" -> listOf("ps4torrent.net")
            "torfiles" -> listOf("torfiles.ru")
            else -> emptyList()
        }
        return allowed.any { d -> host == d || host.endsWith(".$d") }
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun showAuthBrowserDialog(site: String, url: String) {
        if (!isAllowedAuthHost(site, url)) {
            Toast.makeText(this, "Blocked untrusted auth URL", Toast.LENGTH_SHORT).show()
            return
        }
        authDialog?.dismiss()
        val wv = WebView(this)
        wv.setBackgroundColor(currentBgColor)
        wv.settings.javaScriptEnabled = true
        wv.settings.domStorageEnabled = true
        wv.settings.databaseEnabled = true
        wv.settings.allowFileAccess = false
        wv.settings.allowContentAccess = false
        wv.settings.mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
        CookieManager.getInstance().setAcceptThirdPartyCookies(wv, true)
        var captured = false

        val saveCookies = { curUrl: String?, force: Boolean ->
            val target = curUrl ?: url
            if (isAllowedAuthHost(site, target)) {
                val cookies = CookieManager.getInstance().getCookie(target) ?: ""
                val hasAuth = cookies.contains("dle_user_id=") ||
                    cookies.contains("cf_clearance=") ||
                    cookies.contains("bb_session=") ||
                    cookies.contains("PHPSESSID=")
                if (!captured && (force || (site != "pshome" && (cookies.contains("cf_clearance=") || hasAuth)) || (site == "pshome" && cookies.contains("dle_user_id=")))) {
                    if (cookies.isNotEmpty() && (force || hasAuth)) {
                        captured = true
                        RustCore.onAuthCookies(site, cookies, wv.settings.userAgentString ?: "")
                    }
                }
            }
        }

        val dialog = AlertDialog.Builder(this)
            .setTitle(site)
            .setView(wv)
            .setPositiveButton(android.R.string.ok) { _, _ ->
                saveCookies(wv.url, true)
            }
            .setNegativeButton(android.R.string.cancel, null)
            .create()
        dialog.setOnDismissListener {
            authDialog = null
            runCatching {
                wv.stopLoading()
                wv.destroy()
            }.onFailure {
                android.util.Log.w("MainActivity", "Failed to destroy auth WebView on dismiss: ${it.message}")
            }
        }
        authDialog = dialog

        wv.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
                val u = request?.url ?: return true
                val scheme = u.scheme?.lowercase(Locale.ROOT) ?: ""
                return scheme != "https"
            }

            override fun onPageFinished(view: WebView?, curUrl: String?) {
                saveCookies(curUrl, false)
                if (captured) {
                    dialog.dismiss()
                }
            }
        }
        wv.loadUrl(url)
        dialog.show()
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (resultCode != RESULT_OK || data == null) return
        if (requestCode == REQ_PICK_FILES) {
            val uris = mutableListOf<Uri>()
            val clip = data.clipData
            if (clip != null) {
                for (i in 0 until clip.itemCount) {
                    uris.add(clip.getItemAt(i).uri)
                }
            } else {
                data.data?.let { uris.add(it) }
            }
            if (uris.isNotEmpty()) {
                importPickedUris(uris, pendingPickMode)
            }
        } else if (requestCode == REQ_PICK_FOLDER) {
            val uri = data.data ?: return
            val docPath = uri.path ?: return
            val clean = if (docPath.contains("primary:")) {
                File(Environment.getExternalStorageDirectory(), docPath.substringAfter("primary:")).absolutePath
            } else if (docPath.contains("/tree/")) {
                val seg = docPath.substringAfter("/tree/")
                val vol = seg.substringBefore(':')
                val rel = seg.substringAfter(':', "")
                val cand = File("/storage/$vol", rel)
                if (cand.exists()) cand.absolutePath else {
                    android.util.Log.w("MainActivity", "Unmapped SAF tree URI: $uri; falling back to private dir")
                    activeDataDir().absolutePath
                }
            } else {
                android.util.Log.w("MainActivity", "Unmapped folder URI: $uri; falling back to private dir")
                activeDataDir().absolutePath
            }
            RustCore.onFolderPicked(clean, pendingFolderTarget)
        }
    }

    private fun resolveDirectFilePath(uri: Uri): String? {
        if ("file".equals(uri.scheme, ignoreCase = true)) {
            val f = uri.path?.let { File(it) }
            if (f != null && f.exists() && f.canRead()) return f.absolutePath
        }
        val docPath = uri.path ?: return null
        val cand = when {
            docPath.contains("primary:") ->
                File(Environment.getExternalStorageDirectory(), docPath.substringAfter("primary:"))
            docPath.contains("/document/") && docPath.contains(':') -> {
                val seg = docPath.substringAfter("/document/")
                val vol = seg.substringBefore(':')
                val rel = seg.substringAfter(':', "")
                if (vol.equals("primary", ignoreCase = true)) {
                    File(Environment.getExternalStorageDirectory(), rel)
                } else {
                    File("/storage/$vol", rel)
                }
            }
            else -> null
        }
        return if (cand != null && cand.exists() && cand.isFile && cand.canRead()) cand.absolutePath else null
    }

    private fun copyUriToCache(uri: Uri): String? {
        var name = "imported_${System.currentTimeMillis()}.pkg"
        var size = -1L
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { c ->
            if (c.moveToFirst()) {
                name = c.getString(0) ?: name
                if (!c.isNull(1)) size = c.getLong(1)
            }
        }
        val safeName = File(name).name.ifBlank { "imported_${System.currentTimeMillis()}.pkg" }
        val baseDir = activeDataDir()
        val importsDir = File(baseDir, "imports").apply { mkdirs() }
        // Prune stale imported copies older than 24h to prevent multi-GB storage bloat
        runCatching {
            val cutoff = System.currentTimeMillis() - 24L * 60L * 60L * 1000L
            importsDir.listFiles()?.forEach { f ->
                if (f.isFile && f.lastModified() < cutoff) f.delete()
            }
        }
        val minFreeReserve = 64L * 1024L * 1024L
        if (size > 0 && baseDir.usableSpace < size + minFreeReserve) {
            return null
        }
        val dest = File(importsDir, safeName)
        return runCatching {
            contentResolver.openInputStream(uri)?.use { input ->
                FileOutputStream(dest).use { output ->
                    val buf = ByteArray(1024 * 1024)
                    while (true) {
                        if (baseDir.usableSpace < minFreeReserve) {
                            throw java.io.IOException("Insufficient free storage space during import")
                        }
                        val n = input.read(buf)
                        if (n <= 0) break
                        output.write(buf, 0, n)
                    }
                }
            }
            dest.absolutePath
        }.onFailure {
            dest.delete()
            android.util.Log.w("MainActivity", "Failed to copy picked URI to cache: ${it.message}")
        }.getOrNull()
    }

    private fun registerExternalOtgRoots() {
        runCatching {
            val roots = JSONArray()
            val sm = getSystemService(Context.STORAGE_SERVICE) as StorageManager
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                sm.storageVolumes.forEach { vol ->
                    val dir = vol.directory
                    if (dir != null && dir.exists() && dir.canRead()) {
                        roots.put(dir.absolutePath)
                    }
                }
            } else {
                File("/storage").listFiles()?.forEach { f ->
                    if (f.isDirectory && f.name != "self" && f.name != "emulated" && f.canRead()) {
                        roots.put(f.absolutePath)
                    }
                }
            }
            RustCore.setExternalStorageRoots(roots.toString())
        }.onFailure {
            android.util.Log.w("MainActivity", "Failed to register external OTG storage roots: ${it.message}")
        }
    }

    override fun onResume() {
        super.onResume()
        if (::webView.isInitialized) {
            runCatching { webView.onResume() }
                .onFailure { android.util.Log.w("MainActivity", "Failed to resume WebView: ${it.message}") }
        }
        migrateLegacySharedSettingsToPrivateIfNeeded()
        registerExternalOtgRoots()
        window.decorView.post { if (!isFinishing && !isDestroyed) applyImmersiveFullscreen() }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) {
            applyImmersiveFullscreen()
        }
    }

    private fun applyImmersiveFullscreen() {
        val decor = window.peekDecorView() ?: return
        @Suppress("DEPRECATION")
        run {
            window.statusBarColor = Color.TRANSPARENT
            window.navigationBarColor = Color.TRANSPARENT
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.isNavigationBarContrastEnforced = false
            window.isStatusBarContrastEnforced = false
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            window.attributes = window.attributes.apply {
                layoutInDisplayCutoutMode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
                } else {
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
                }
            }
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            runCatching {
                window.setDecorFitsSystemWindows(false)
                (decor.windowInsetsController ?: window.insetsController)?.let { ctrl ->
                    ctrl.systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                    val lightMask = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
                        WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
                    ctrl.setSystemBarsAppearance(if (currentLightTheme) lightMask else 0, lightMask)
                    ctrl.hide(WindowInsets.Type.statusBars() or WindowInsets.Type.navigationBars())
                }
            }.onFailure {
                android.util.Log.w("MainActivity", "Failed to apply immersive system UI insets: ${it.message}")
            }
        } else {
            @Suppress("DEPRECATION")
            var flags = (
                View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY or
                    View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                    View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or
                    View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
                    View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or
                    View.SYSTEM_UI_FLAG_FULLSCREEN
            )
            if (currentLightTheme) {
                @Suppress("DEPRECATION")
                flags = flags or View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR
            }
            @Suppress("DEPRECATION")
            decor.systemUiVisibility = flags
        }
    }

    private fun enablePhoneGameBoosterIntegration() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            runCatching {
                display?.supportedModes?.maxByOrNull { it.refreshRate }?.let { maxMode ->
                    window.attributes = window.attributes.apply {
                        preferredDisplayModeId = maxMode.modeId
                    }
                }
            }.onFailure {
                android.util.Log.w("MainActivity", "Failed to set preferred high-refresh display mode: ${it.message}")
            }
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            runCatching {
                val gameManager = getSystemService(android.app.GameManager::class.java)
                gameManager?.setGameState(
                    android.app.GameState(false, android.app.GameState.MODE_GAMEPLAY_UNINTERRUPTIBLE)
                )
            }.onFailure {
                android.util.Log.w("MainActivity", "Failed to update GameManager state: ${it.message}")
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIncomingIntent(intent)
        applyImmersiveFullscreen()
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (remotePlayActive) {
            val isGamepad = (event.source and InputDevice.SOURCE_GAMEPAD) == InputDevice.SOURCE_GAMEPAD ||
                (event.source and InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK
            if (isGamepad && (event.keyCode == KeyEvent.KEYCODE_BUTTON_B || event.keyCode == KeyEvent.KEYCODE_BACK)) {
                return webView.dispatchKeyEvent(event)
            }
        }
        return super.dispatchKeyEvent(event)
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        handleBackAction()
    }

    override fun onPause() {
        if (::webView.isInitialized) {
            runCatching { webView.onPause() }
        }
        super.onPause()
    }

    override fun onDestroy() {
        runCatching { authDialog?.dismiss() }
            .onFailure { android.util.Log.w("MainActivity", "Failed to dismiss auth dialog in onDestroy: ${it.message}") }
        authDialog = null
        runCatching { customFullscreenCallback?.onCustomViewHidden() }
            .onFailure { android.util.Log.w("MainActivity", "Failed to hide custom fullscreen view in onDestroy: ${it.message}") }
        customFullscreenView = null
        customFullscreenCallback = null
        if (::webView.isInitialized) {
            runCatching {
                webView.removeJavascriptInterface("StormAndroid")
                webView.stopLoading()
                webView.destroy()
            }.onFailure {
                android.util.Log.w("MainActivity", "Failed to destroy WebView in onDestroy: ${it.message}")
            }
        }
        super.onDestroy()
    }
}
