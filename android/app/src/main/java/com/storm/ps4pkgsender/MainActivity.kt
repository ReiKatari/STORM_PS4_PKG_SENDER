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
    }

    private lateinit var webView: WebView
    private var serverPort: Int = 0
    private var sessionToken: String = ""
    private var pendingFolderTarget: String = "downloads"
    private var pendingPickMode: String = "pkg"
    private var remotePlayActive: Boolean = false
    private var customFullscreenView: View? = null
    private var customFullscreenCallback: WebChromeClient.CustomViewCallback? = null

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
        return if (hasAllFilesAccess()) {
            stormRoot.apply { mkdirs() }
        } else {
            File(filesDir, "storm_ps4_pkg_sender").apply { mkdirs() }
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

        val dataDir = activeDataDir()
        val endpoint = RustCore.startServer(dataDir.absolutePath, detectOsLanguage())
        registerExternalOtgRoots()
        val parts = endpoint.split(":", limit = 2)
        serverPort = parts.getOrNull(0)?.toIntOrNull() ?: 0
        sessionToken = parts.getOrNull(1) ?: ""

        val fgsIntent = Intent(this, StormBackgroundService::class.java)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            startForegroundService(fgsIntent)
        } else {
            startService(fgsIntent)
        }

        webView = WebView(this)
        webView.setBackgroundColor(Color.parseColor("#0D0B18"))
        val ws = webView.settings
        ws.javaScriptEnabled = true
        ws.domStorageEnabled = true
        ws.databaseEnabled = true
        ws.allowFileAccess = false
        ws.allowContentAccess = false
        ws.mediaPlaybackRequiresUserGesture = false
        ws.mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
        ws.useWideViewPort = true
        ws.loadWithOverviewMode = true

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
                }
                return true
            }
        }
        webView.addJavascriptInterface(AndroidBridge(), "StormAndroid")
        setContentView(webView)
        applyImmersiveFullscreen()
        enablePhoneGameBoosterIntegration()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(
                android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT
            ) {
                webView.evaluateJavascript("window.__stormBack && window.__stormBack()", null)
            }
        }
        window.decorView.post { if (!isFinishing && !isDestroyed) applyImmersiveFullscreen() }
        webView.loadUrl("http://127.0.0.1:$serverPort/?token=$sessionToken")

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && !hasAllFilesAccess()) {
            val prefs = getSharedPreferences("storm_prefs", Context.MODE_PRIVATE)
            if (!prefs.getBoolean("asked_all_files_once", false)) {
                prefs.edit().putBoolean("asked_all_files_once", true).apply()
                runCatching {
                    startActivity(Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:$packageName")))
                }
            }
        }
    }

    inner class AndroidBridge {
        @JavascriptInterface
        fun onAction(jsonStr: String) {
            runOnUiThread {
                val obj = runCatching { JSONObject(jsonStr) }.getOrNull() ?: return@runOnUiThread
                when (obj.optString("action")) {
                    "pickFiles" -> {
                        pendingPickMode = obj.optString("mode", "pkg").ifBlank { "pkg" }
                        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                            addCategory(Intent.CATEGORY_OPENABLE)
                            type = "*/*"
                            putExtra(Intent.EXTRA_ALLOW_MULTIPLE, pendingPickMode == "pkg")
                        }
                        startActivityForResult(intent, REQ_PICK_FILES)
                    }
                    "pickFolder" -> {
                        pendingFolderTarget = obj.optString("target", "downloads")
                        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)
                        startActivityForResult(intent, REQ_PICK_FOLDER)
                    }
                    "openExternal" -> {
                        val u = obj.optString("url")
                        if (u.startsWith("https://") || u.startsWith("http://")) {
                            runCatching { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(u))) }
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
                        Toast.makeText(this@MainActivity, "Copied", Toast.LENGTH_SHORT).show()
                    }
                    "sharePath" -> {
                        val path = obj.optString("path")
                        val f = File(path)
                        if (f.exists()) {
                            Toast.makeText(this@MainActivity, f.absolutePath, Toast.LENGTH_LONG).show()
                        }
                    }
                    "exitApp" -> {
                        runCatching { stopService(Intent(this@MainActivity, StormBackgroundService::class.java)) }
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
                                }
                                return@runOnUiThread
                            }
                            val uri = StormFileProvider.getUriForFile(this@MainActivity, f)
                            val inst = Intent(Intent.ACTION_VIEW).apply {
                                setDataAndType(uri, "application/vnd.android.package-archive")
                                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
                            }
                            runCatching { startActivity(inst) }
                        }
                    }
                }
            }
        }
    }

    private fun isAllowedAuthHost(site: String, rawUrl: String?): Boolean {
        val host = runCatching { Uri.parse(rawUrl ?: "").host?.lowercase() }.getOrNull() ?: return false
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
        val wv = WebView(this)
        wv.settings.javaScriptEnabled = true
        wv.settings.domStorageEnabled = true
        wv.settings.databaseEnabled = true
        wv.settings.mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
        CookieManager.getInstance().setAcceptThirdPartyCookies(wv, true)
        var captured = false

        val saveCookies = { curUrl: String?, force: Boolean ->
            val target = curUrl ?: url
            if (!isAllowedAuthHost(site, target)) {
                // Never harvest cookies from unrelated redirect or OAuth origins
            } else {
                val cookies = CookieManager.getInstance().getCookie(target) ?: ""
                val hasAuth = cookies.contains("dle_user_id=") ||
                    cookies.contains("cf_clearance=") ||
                    cookies.contains("bb_session=") ||
                    cookies.contains("PHPSESSID=")
                if (!captured && (force || (site != "pshome" && cookies.contains("cf_clearance=")) || (site == "pshome" && cookies.contains("dle_user_id=")))) {
                    if (cookies.isNotEmpty() && (force || hasAuth)) {
                        captured = true
                        RustCore.onAuthCookies(site, cookies, wv.settings.userAgentString ?: "")
                        Toast.makeText(this@MainActivity, "Session saved: $site", Toast.LENGTH_SHORT).show()
                    }
                }
            }
        }

        val dialog = AlertDialog.Builder(this)
            .setTitle("Authorization: $site")
            .setView(wv)
            .setPositiveButton("Save session") { _, _ ->
                saveCookies(wv.url, true)
            }
            .setNegativeButton("Close", null)
            .create()
        dialog.setOnDismissListener {
            runCatching {
                wv.stopLoading()
                wv.destroy()
            }
        }

        wv.webViewClient = object : WebViewClient() {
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
                val mode = pendingPickMode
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
                if (cand.exists()) cand.absolutePath else activeDataDir().absolutePath
            } else {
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
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) name = c.getString(0) ?: name
        }
        val safeName = File(name).name.ifBlank { "imported_${System.currentTimeMillis()}.pkg" }
        val dest = File(activeDataDir(), "imports/$safeName")
        dest.parentFile?.mkdirs()
        return runCatching {
            contentResolver.openInputStream(uri)?.use { input ->
                FileOutputStream(dest).use { output ->
                    val buf = ByteArray(1024 * 1024)
                    while (true) {
                        val n = input.read(buf)
                        if (n <= 0) break
                        output.write(buf, 0, n)
                    }
                }
            }
            dest.absolutePath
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
        }
    }

    override fun onResume() {
        super.onResume()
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
                    ctrl.hide(WindowInsets.Type.statusBars() or WindowInsets.Type.navigationBars())
                }
            }
        } else {
            @Suppress("DEPRECATION")
            decor.systemUiVisibility = (
                View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY or
                    View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                    View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or
                    View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
                    View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or
                    View.SYSTEM_UI_FLAG_FULLSCREEN
            )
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
            }
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            runCatching {
                val gameManager = getSystemService(android.app.GameManager::class.java)
                gameManager?.setGameState(
                    android.app.GameState(false, android.app.GameState.MODE_GAMEPLAY_UNINTERRUPTIBLE)
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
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
        if (customFullscreenView != null) {
            customFullscreenCallback?.onCustomViewHidden()
            return
        }
        webView.evaluateJavascript("window.__stormBack && window.__stormBack()", null)
    }
}
