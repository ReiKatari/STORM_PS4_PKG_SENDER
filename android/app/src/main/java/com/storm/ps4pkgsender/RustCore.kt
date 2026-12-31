package com.storm.ps4pkgsender

object RustCore {
    init {
        System.loadLibrary("storm_ps4_sender_core")
    }

    external fun startServer(dataDir: String, osLang: String): String
    external fun onFilesPicked(pathsJson: String, mode: String)
    external fun onFolderPicked(path: String, target: String)
    external fun onAuthCookies(site: String, cookie: String, userAgent: String)
    external fun setExternalStorageRoots(rootsJson: String)
    external fun getActiveTaskCount(): Int
    external fun getActiveTaskLabel(): String
    external fun cancelAllTasks()
}
